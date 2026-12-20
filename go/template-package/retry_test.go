package templatepackage

import (
	"context"
	"errors"
	"fmt"
	"testing"
	"time"
)

var fast = Policy{MaxAttempts: 3, InitialBackoff: time.Millisecond, MaxBackoff: time.Millisecond}

func TestDoReturnsTheFirstSuccess(t *testing.T) {
	calls := 0
	v, err := Do(context.Background(), fast, func(_ context.Context, attempt int) (string, error) {
		calls++
		if attempt < 3 {
			return "", errors.New("transient")
		}
		return "done", nil
	})
	if v != "done" || err != nil || calls != 3 {
		t.Fatalf("v=%q err=%v calls=%d", v, err, calls)
	}
}

func TestDoReturnsTheLastErrorWhenExhausted(t *testing.T) {
	_, err := Do(context.Background(), fast, func(_ context.Context, attempt int) (int, error) {
		return 0, fmt.Errorf("fail %d", attempt)
	})
	if err == nil || err.Error() != "fail 3" {
		t.Fatalf("got %v", err)
	}
}

func TestPermanentStopsAtOnce(t *testing.T) {
	notFound := errors.New("not found")
	calls := 0
	err := Retry(context.Background(), fast, func(context.Context, int) error {
		calls++
		return Permanent(notFound)
	})
	if calls != 1 || !errors.Is(err, notFound) || err.Error() != "not found" {
		t.Fatalf("calls=%d err=%v", calls, err)
	}
	if Permanent(nil) != nil {
		t.Fatal("Permanent(nil) must be nil")
	}
}

func TestDoStopsWhenTheContextEnds(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	slow := Policy{MaxAttempts: 0, InitialBackoff: time.Hour, MaxBackoff: time.Hour}
	calls := 0
	err := Retry(ctx, slow, func(context.Context, int) error {
		calls++
		cancel()
		return errors.New("down")
	})
	if calls != 1 || !errors.Is(err, context.Canceled) {
		t.Fatalf("calls=%d err=%v", calls, err)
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
		if d := p.Backoff(1000); d > 1250*time.Millisecond {
			t.Fatalf("attempt 1000: %v", d)
		}
	}
}
