// Package kafka wraps franz-go with the conventions every service uses:
// JSON payloads, retries, and a consumer that dead-letters messages it
// cannot handle to <topic><dlq suffix>.
package kafka

import (
	"context"
	"crypto/tls"
	"encoding/json"
	"errors"
	"fmt"
	"log/slog"
	"strconv"
	"time"

	"github.com/prometheus/client_golang/prometheus"
	"github.com/twmb/franz-go/pkg/kgo"
	"github.com/twmb/franz-go/pkg/sasl/plain"
	"github.com/twmb/franz-go/pkg/sasl/scram"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/config"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/metrics"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/retry"
)

// baseOptions are the connection settings shared by producers and consumers.
func baseOptions(cfg *config.KafkaConfig) []kgo.Opt {
	opts := []kgo.Opt{
		kgo.SeedBrokers(cfg.Brokers...),
		kgo.ClientID(cfg.ClientID),
	}
	if cfg.TLS {
		opts = append(opts, kgo.DialTLSConfig(&tls.Config{MinVersion: tls.VersionTLS12}))
	}
	if s := cfg.SASL; s != nil {
		switch s.Mechanism {
		case "PLAIN":
			opts = append(opts, kgo.SASL(plain.Auth{User: s.Username, Pass: s.Password}.AsMechanism()))
		case "SCRAM-SHA-256":
			opts = append(opts, kgo.SASL(scram.Auth{User: s.Username, Pass: s.Password}.AsSha256Mechanism()))
		default:
			opts = append(opts, kgo.SASL(scram.Auth{User: s.Username, Pass: s.Password}.AsSha512Mechanism()))
		}
	}
	return opts
}

// Producer publishes JSON. It connects lazily, so the service starts even
// when the broker is down; readiness reports it until it is reachable.
type Producer struct {
	client *kgo.Client
}

func NewProducer(cfg *config.KafkaConfig) (*Producer, error) {
	client, err := kgo.NewClient(append(baseOptions(cfg),
		kgo.AllowAutoTopicCreation(),
		kgo.ProducerLinger(5*time.Millisecond),
	)...)
	if err != nil {
		return nil, fmt.Errorf("creating Kafka producer: %w", err)
	}
	return &Producer{client: client}, nil
}

// PublishJSON sends payload as JSON to topic and waits for the broker to
// acknowledge it, retrying with backoff.
func (p *Producer) PublishJSON(ctx context.Context, topic, key string, payload any) error {
	value, err := json.Marshal(payload)
	if err != nil {
		return fmt.Errorf("encoding %s payload: %w", topic, err)
	}
	return p.Send(ctx, &kgo.Record{Topic: topic, Key: []byte(key), Value: value})
}

// Send produces one record, retrying with backoff.
func (p *Producer) Send(ctx context.Context, rec *kgo.Record) error {
	return retry.Do(ctx, retry.Default, func(ctx context.Context, _ int) error {
		// Copy: franz-go fills in fields on the record it is given.
		r := *rec
		return p.client.ProduceSync(ctx, &r).FirstErr()
	})
}

// Ping is the readiness check: it succeeds once a broker answers.
func (p *Producer) Ping(ctx context.Context) error { return p.client.Ping(ctx) }

// Close flushes buffered records (up to ctx's deadline) and disconnects.
func (p *Producer) Close(ctx context.Context) {
	if err := p.client.Flush(ctx); err != nil {
		slog.Warn("flushing Kafka producer failed", "error", err)
	}
	p.client.Close()
}

// Message is one received record.
type Message struct {
	Topic     string
	Partition int32
	Offset    int64
	Key       []byte
	Value     []byte
	Headers   map[string]string
}

// JSON decodes the value into dst. A bad payload is a permanent error: it
// goes straight to the DLQ.
func (m Message) JSON(dst any) error {
	if err := json.Unmarshal(m.Value, dst); err != nil {
		return retry.Permanent(fmt.Errorf("invalid JSON payload: %w", err))
	}
	return nil
}

// Handler handles one message. Return retry.Permanent(err) for failures that
// never pass on retry (bad payload); any other error is retried with backoff,
// then dead-lettered. Delivery is at-least-once, so handling must be idempotent.
type Handler func(ctx context.Context, m Message) error

var (
	consumed = prometheus.NewCounterVec(prometheus.CounterOpts{
		Name: "kafka_messages_consumed_total",
		Help: "Kafka messages handled, by topic and outcome (ok, dlq)",
	}, []string{"topic", "outcome"})
	handleDuration = prometheus.NewHistogramVec(prometheus.HistogramOpts{
		Name: "kafka_message_handle_duration_seconds",
		Help: "Time to handle one Kafka message, retries included",
	}, []string{"topic", "outcome"})
)

func init() { metrics.Registry.MustRegister(consumed, handleDuration) }

// sender is what the consumer needs from a producer, so tests can fake it.
type sender interface {
	Send(ctx context.Context, rec *kgo.Record) error
}

// Consumer runs a consumer group. Offsets are committed only after every
// polled message is handled or safely in the DLQ.
type Consumer struct {
	client    *kgo.Client
	dlq       sender
	dlqSuffix string
	policy    retry.Policy
	handler   Handler
}

func NewConsumer(cfg *config.KafkaConfig, dlq *Producer, handler Handler) (*Consumer, error) {
	client, err := kgo.NewClient(append(baseOptions(cfg),
		kgo.ConsumerGroup(cfg.GroupID),
		kgo.ConsumeTopics(cfg.ConsumeTopics...),
		kgo.DisableAutoCommit(),
		// Hold rebalances until the polled batch is committed.
		kgo.BlockRebalanceOnPoll(),
	)...)
	if err != nil {
		return nil, fmt.Errorf("creating Kafka consumer: %w", err)
	}
	return &Consumer{client: client, dlq: dlq, dlqSuffix: cfg.DLQSuffix, policy: retry.Default, handler: handler}, nil
}

// Run consumes until ctx is cancelled, then leaves the group.
func (c *Consumer) Run(ctx context.Context) {
	defer c.client.Close()
	for {
		fetches := c.client.PollFetches(ctx)
		if ctx.Err() != nil {
			return
		}
		fetches.EachError(func(topic string, partition int32, err error) {
			slog.ErrorContext(ctx, "Kafka fetch failed", "topic", topic, "partition", partition, "error", err)
		})

		var done []*kgo.Record
		var stopped bool
		fetches.EachRecord(func(rec *kgo.Record) {
			if stopped {
				return
			}
			if err := c.process(ctx, rec); err != nil {
				// Shutdown interrupted it: leave it uncommitted for the next owner.
				stopped = true
				return
			}
			done = append(done, rec)
		})
		if len(done) > 0 {
			if err := c.client.CommitRecords(context.WithoutCancel(ctx), done...); err != nil {
				slog.ErrorContext(ctx, "committing offsets failed", "error", err)
			}
		}
		c.client.AllowRebalance()
		if stopped {
			return
		}
	}
}

// process handles one record with retries, then dead-letters it. It returns
// an error only when shutdown interrupts it before the record is settled.
func (c *Consumer) process(ctx context.Context, rec *kgo.Record) error {
	start := time.Now()
	msg := toMessage(rec)

	err := retry.Do(ctx, c.policy, func(ctx context.Context, attempt int) error {
		err := c.handler(ctx, msg)
		if err != nil && !retry.IsPermanent(err) && attempt < c.policy.MaxAttempts {
			slog.WarnContext(ctx, "handler failed, retrying", "topic", msg.Topic, "offset", msg.Offset, "attempt", attempt, "error", err)
		}
		return err
	})
	if err == nil {
		record(msg.Topic, "ok", start)
		return nil
	}
	if ctx.Err() != nil {
		return ctx.Err()
	}
	if err := c.deadLetter(ctx, rec, err); err != nil {
		return err
	}
	record(msg.Topic, "dlq", start)
	return nil
}

// deadLetter publishes rec to the DLQ, retrying until it works or shutdown starts.
func (c *Consumer) deadLetter(ctx context.Context, rec *kgo.Record, cause error) error {
	dlqTopic := rec.Topic + c.dlqSuffix
	reason := cause.Error()
	if len(reason) > 1000 {
		reason = reason[:1000]
	}
	headers := append(append([]kgo.RecordHeader{}, rec.Headers...),
		kgo.RecordHeader{Key: "x-dlq-error", Value: []byte(reason)},
		kgo.RecordHeader{Key: "x-dlq-source-topic", Value: []byte(rec.Topic)},
		kgo.RecordHeader{Key: "x-dlq-source-partition", Value: []byte(strconv.Itoa(int(rec.Partition)))},
		kgo.RecordHeader{Key: "x-dlq-source-offset", Value: []byte(strconv.FormatInt(rec.Offset, 10))},
	)
	slog.ErrorContext(ctx, "sending message to dead-letter topic", "topic", rec.Topic, "offset", rec.Offset, "dlq", dlqTopic, "error", cause)

	forever := c.policy
	forever.MaxAttempts = 0
	return retry.Do(ctx, forever, func(ctx context.Context, _ int) error {
		err := c.dlq.Send(ctx, &kgo.Record{Topic: dlqTopic, Key: rec.Key, Value: rec.Value, Headers: headers})
		if err != nil && !errors.Is(err, context.Canceled) {
			slog.ErrorContext(ctx, "dead-letter publish failed; retrying", "dlq", dlqTopic, "error", err)
		}
		return err
	})
}

func toMessage(rec *kgo.Record) Message {
	headers := make(map[string]string, len(rec.Headers))
	for _, h := range rec.Headers {
		headers[h.Key] = string(h.Value)
	}
	return Message{Topic: rec.Topic, Partition: rec.Partition, Offset: rec.Offset, Key: rec.Key, Value: rec.Value, Headers: headers}
}

func record(topic, outcome string, start time.Time) {
	consumed.WithLabelValues(topic, outcome).Inc()
	handleDuration.WithLabelValues(topic, outcome).Observe(time.Since(start).Seconds())
}
