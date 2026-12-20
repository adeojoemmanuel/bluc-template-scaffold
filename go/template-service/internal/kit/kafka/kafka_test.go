package kafka

import (
	"context"
	"errors"
	"testing"
	"time"

	"github.com/twmb/franz-go/pkg/kgo"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/retry"
)

// fakeSender records what would have gone to the DLQ.
type fakeSender struct{ sent []*kgo.Record }

func (f *fakeSender) Send(_ context.Context, rec *kgo.Record) error {
	f.sent = append(f.sent, rec)
	return nil
}

func newTestConsumer(h Handler) (*Consumer, *fakeSender) {
	dlq := &fakeSender{}
	return &Consumer{
		dlq:       dlq,
		dlqSuffix: ".dlq",
		policy:    retry.Policy{MaxAttempts: 3, InitialBackoff: time.Millisecond, MaxBackoff: time.Millisecond},
		handler:   h,
	}, dlq
}

func testRecord(value string) *kgo.Record {
	return &kgo.Record{Topic: "t", Partition: 0, Offset: 7, Key: []byte("k"), Value: []byte(value)}
}

func header(rec *kgo.Record, key string) string {
	for _, h := range rec.Headers {
		if h.Key == key {
			return string(h.Value)
		}
	}
	return ""
}

func TestHandlesJSONWithoutDeadLettering(t *testing.T) {
	var got map[string]int
	c, dlq := newTestConsumer(func(_ context.Context, m Message) error { return m.JSON(&got) })
	if err := c.process(context.Background(), testRecord(`{"a":1}`)); err != nil {
		t.Fatal(err)
	}
	if got["a"] != 1 || len(dlq.sent) != 0 {
		t.Fatalf("got=%v dlq=%d", got, len(dlq.sent))
	}
}

func TestRetriesThenDeadLetters(t *testing.T) {
	calls := 0
	c, dlq := newTestConsumer(func(context.Context, Message) error {
		calls++
		return errors.New("db down")
	})
	if err := c.process(context.Background(), testRecord(`{}`)); err != nil {
		t.Fatal(err)
	}
	if calls != 3 || len(dlq.sent) != 1 {
		t.Fatalf("calls=%d dlq=%d", calls, len(dlq.sent))
	}
	sent := dlq.sent[0]
	if sent.Topic != "t.dlq" || string(sent.Key) != "k" || header(sent, "x-dlq-error") != "db down" ||
		header(sent, "x-dlq-source-offset") != "7" {
		t.Fatalf("unexpected DLQ record: %+v", sent)
	}
}

func TestPermanentErrorSkipsRetries(t *testing.T) {
	calls := 0
	c, dlq := newTestConsumer(func(context.Context, Message) error {
		calls++
		return retry.Permanent(errors.New("bad"))
	})
	_ = c.process(context.Background(), testRecord(`{}`))
	if calls != 1 || len(dlq.sent) != 1 {
		t.Fatalf("calls=%d dlq=%d", calls, len(dlq.sent))
	}
}

func TestInvalidJSONIsPermanent(t *testing.T) {
	calls := 0
	c, dlq := newTestConsumer(func(_ context.Context, m Message) error {
		calls++
		var v any
		return m.JSON(&v)
	})
	_ = c.process(context.Background(), testRecord(`not json`))
	if calls != 1 || len(dlq.sent) != 1 || header(dlq.sent[0], "x-dlq-error")[:20] != "invalid JSON payload" {
		t.Fatalf("calls=%d dlq=%+v", calls, dlq.sent)
	}
}

func TestShutdownLeavesMessageUncommitted(t *testing.T) {
	ctx, cancel := context.WithCancel(context.Background())
	c, dlq := newTestConsumer(func(context.Context, Message) error {
		cancel()
		return errors.New("db down")
	})
	if err := c.process(ctx, testRecord(`{}`)); err == nil {
		t.Fatal("expected process to report the interruption")
	}
	if len(dlq.sent) != 0 {
		t.Fatal("an interrupted message must not be dead-lettered")
	}
}
