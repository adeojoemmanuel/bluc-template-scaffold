// Package retry runs fallible operations with exponential backoff and jitter.
package retry

import (
	"context"
	"errors"
	"math"
	"math/rand/v2"
	"time"
)

// Policy says how many times to try and how long to wait in between.
type Policy struct {
	// MaxAttempts counts the first attempt. 1 means no retries; 0 means forever.
	MaxAttempts    int
	InitialBackoff time.Duration
	MaxBackoff     time.Duration
}

// Default is 5 attempts, 200 ms doubling up to 10 s.
var Default = Policy{MaxAttempts: 5, InitialBackoff: 200 * time.Millisecond, MaxBackoff: 10 * time.Second}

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

// Permanent marks err as one that will never pass on retry: Do returns it at once.
func Permanent(err error) error {
	if err == nil {
		return nil
	}
	return permanentError{err}
}

// IsPermanent reports whether err, or an error it wraps, was marked with Permanent.
func IsPermanent(err error) bool {
	var p permanentError
	return errors.As(err, &p)
}

// Do runs op until it succeeds, returns a Permanent error, attempts run out,
// or ctx is done. It returns the last error (unwrapped from Permanent).
func Do(ctx context.Context, p Policy, op func(ctx context.Context, attempt int) error) error {
	for attempt := 1; ; attempt++ {
		err := op(ctx, attempt)
		if err == nil {
			return nil
		}
		var perm permanentError
		if errors.As(err, &perm) {
			return perm.err
		}
		if p.MaxAttempts > 0 && attempt >= p.MaxAttempts {
			return err
		}
		timer := time.NewTimer(p.Backoff(attempt))
		select {
		case <-ctx.Done():
			timer.Stop()
			return errors.Join(err, ctx.Err())
		case <-timer.C:
		}
	}
}
