package templatepackage

import (
	"context"
	"errors"
	"math"
	"math/rand/v2"
	"time"
)

// Policy says how many times to try and how long to wait in between.
type Policy struct {
	// MaxAttempts counts the first attempt. 1 means no retries; 0 means
	// retry until the context is done.
	MaxAttempts int
	// InitialBackoff is the delay before the first retry.
	InitialBackoff time.Duration
	// MaxBackoff caps any single delay.
	MaxBackoff time.Duration
}

// DefaultPolicy is 5 attempts, 200 ms doubling up to 10 s.
var DefaultPolicy = Policy{MaxAttempts: 5, InitialBackoff: 200 * time.Millisecond, MaxBackoff: 10 * time.Second}

// Backoff is the delay before retry number attempt (1-based): doubling,
// capped at MaxBackoff, with ±25% jitter so clients that failed together
// don't retry together.
func (p Policy) Backoff(attempt int) time.Duration {
	base := float64(p.InitialBackoff) * math.Pow(2, float64(max(attempt-1, 0)))
	capped := math.Min(base, float64(p.MaxBackoff))
	// Jitter only spreads retries out; it needs no cryptographic randomness.
	return time.Duration(capped * (0.75 + rand.Float64()*0.5)) //nolint:gosec // G404: not security-sensitive
}

type permanentError struct{ err error }

func (e permanentError) Error() string { return e.err.Error() }
func (e permanentError) Unwrap() error { return e.err }

// Permanent marks err as one that will never pass on retry, such as a 4xx
// response: Do returns it at once. Permanent(nil) is nil.
func Permanent(err error) error {
	if err == nil {
		return nil
	}
	return permanentError{err}
}

// Do runs op until it returns a value, returns a Permanent error, attempts
// run out, or ctx is done. op gets the 1-based attempt number. Do returns
// the last error, with the Permanent marker removed; if ctx ended the wait,
// the error also matches ctx.Err() with errors.Is.
func Do[T any](ctx context.Context, p Policy, op func(ctx context.Context, attempt int) (T, error)) (T, error) {
	for attempt := 1; ; attempt++ {
		v, err := op(ctx, attempt)
		if err == nil {
			return v, nil
		}
		var perm permanentError
		if errors.As(err, &perm) {
			return v, perm.err
		}
		if p.MaxAttempts > 0 && attempt >= p.MaxAttempts {
			return v, err
		}
		timer := time.NewTimer(p.Backoff(attempt))
		select {
		case <-ctx.Done():
			timer.Stop()
			return v, errors.Join(err, ctx.Err())
		case <-timer.C:
		}
	}
}

// Retry is Do for operations that return only an error.
func Retry(ctx context.Context, p Policy, op func(ctx context.Context, attempt int) error) error {
	_, err := Do(ctx, p, func(ctx context.Context, attempt int) (struct{}, error) {
		return struct{}{}, op(ctx, attempt)
	})
	return err
}
