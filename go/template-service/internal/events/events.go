// Package events publishes this service's outbound events.
//
// Code depends on the Publisher interface, not on Kafka, so it can be
// tested without a broker and the service runs locally without one.
package events

import (
	"context"
	"encoding/json"
	"log/slog"
)

// Topics this service publishes. Prefix them with the service name so
// ownership is obvious on a shared cluster.
const (
	TopicItemCreated = "template-service.item.created"
)

// Publisher sends one event.
type Publisher interface {
	Publish(ctx context.Context, topic, key string, payload any) error
}

// KafkaPublisher publishes JSON to Kafka. *kafka.Producer satisfies it.
type KafkaPublisher interface {
	PublishJSON(ctx context.Context, topic, key string, payload any) error
}

type kafkaPublisher struct{ p KafkaPublisher }

// NewKafka returns a Publisher backed by a Kafka producer.
func NewKafka(p KafkaPublisher) Publisher { return kafkaPublisher{p} }

func (k kafkaPublisher) Publish(ctx context.Context, topic, key string, payload any) error {
	return k.p.PublishJSON(ctx, topic, key, payload)
}

// LogPublisher logs each event instead of publishing it. Used when
// KAFKA_BROKERS is unset.
type LogPublisher struct{}

func (LogPublisher) Publish(ctx context.Context, topic, key string, payload any) error {
	body, _ := json.Marshal(payload)
	slog.InfoContext(ctx, "event (log-only publisher)", "topic", topic, "key", key, "payload", string(body))
	return nil
}
