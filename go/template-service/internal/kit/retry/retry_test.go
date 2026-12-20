package retry

import (
	"context"
	"errors"
	"testing"
	"time"
)

var fast = Policy{MaxAttempts: 3, InitialBackoff: time.Millisecond, MaxBackoff: time.Millisecond}

func TestRetriesUntilSuccess(t *testing.T) {
	calls := 0
	err := Do(context.Background(), fast, func(context.Context, int) error {
		calls++
		if calls < 3 {
			return errors.New("transient")
		}
		return nil
	})
	if err != nil || calls != 3 {
		t.Fatalf("err=%v calls=%d", err, calls)
	}
}

func TestReturnsLastErrorWhenExhausted(t *testing.T) {
	err := Do(context.Background(), fast, func(_ context.Context, attempt int) error {
		return errors.New("fail " + string(rune('0'+attempt)))
	})
	if err == nil || err.Error() != "fail 3" {
		t.Fatalf("got %v", err)
	}
}

func TestPermanentStopsAtOnceAndIsUnwrapped(t *testing.T) {
	sentinel := errors.New("bad payload")
	calls := 0
	err := Do(context.Background(), fast, func(context.Context, int) error {
		calls++
		return Permanent(sentinel)
	})
	if calls != 1 || !errors.Is(err, sentinel) || IsPermanent(err) {
		t.Fatalf("calls=%d err=%v", calls, err)
	}
}

func TestStopsWhenContextIsCancelled(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	slow := Policy{MaxAttempts: 0, InitialBackoff: time.Hour, MaxBackoff: time.Hour}
	err := Do(ctx, slow, func(context.Context, int) error {
		cancel()
		return errors.New("down")
	})
	if !errors.Is(err, context.Canceled) {
		t.Fatalf("want context.Canceled, got %v", err)
	}
}

func TestBackoffDoublesAndCaps(t *testing.T) {
	p := Policy{InitialBackoff: 100 * time.Millisecond, MaxBackoff: time.Second}
	for range 50 {
		if d := p.Backoff(1); d < 75*time.Millisecond || d > 125*time.Millisecond {
			t.Fatalf("attempt 1: %v", d)
		}
		if d := p.Backoff(3); d < 300*time.Millisecond || d > 500*time.Millisecond {
			t.Fatalf("attempt 3: %v", d)
		}
		if d := p.Backoff(40); d > 1250*time.Millisecond {
			t.Fatalf("attempt 40: %v", d)
		}
	}
}
