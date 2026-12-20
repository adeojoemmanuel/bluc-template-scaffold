// Package consumer is the example Kafka consumer. It runs only when
// KAFKA_BROKERS and TEMPLATE_SERVICE_CONSUME_TOPICS are both set.
//
// Return retry.Permanent(err) for failures that never pass on retry (bad
// payload). Any other error is retried, then dead-lettered to <topic>.dlq.
// Delivery is at-least-once, so handling must be idempotent.
package consumer

import (
	"context"
	"errors"
	"fmt"
	"log/slog"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/items"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/kafka"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/retry"
)

type itemEvent struct {
	ID   uuid.UUID `json:"id"`
	Name string    `json:"name"`
}

// ItemEvents returns the handler for item events.
func ItemEvents(repo items.Repository) kafka.Handler {
	return func(ctx context.Context, m kafka.Message) error {
		var event itemEvent
		if err := m.JSON(&event); err != nil {
			return err
		}
		if event.ID == uuid.Nil || event.Name == "" {
			return retry.Permanent(fmt.Errorf("item event needs id and name"))
		}
		// Idempotent read: replaying the message changes nothing. A database
		// error is returned as is, so it is retried.
		_, err := repo.Get(ctx, event.ID)
		exists := err == nil
		if err != nil && !errors.Is(err, pgx.ErrNoRows) {
			return err
		}
		slog.InfoContext(ctx, "received item event", "topic", m.Topic, "item_id", event.ID, "name", event.Name, "exists", exists)
		return nil
	}
}
