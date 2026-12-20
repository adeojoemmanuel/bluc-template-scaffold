package items

import (
	"context"
	"errors"
	"log/slog"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
	"github.com/prometheus/client_golang/prometheus"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/events"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/httpx"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/metrics"
)

var itemsCreated = prometheus.NewCounter(prometheus.CounterOpts{
	Name: "template_service_items_created_total",
	Help: "Items created",
})

func init() { metrics.Registry.MustRegister(itemsCreated) }

// Service holds the items business logic.
type Service struct {
	repo   Repository
	events events.Publisher
}

func NewService(repo Repository, publisher events.Publisher) *Service {
	return &Service{repo: repo, events: publisher}
}

// Create stores an item and publishes template-service.item.created.
func (s *Service) Create(ctx context.Context, name string, description *string) (Item, error) {
	item, err := s.repo.Insert(ctx, Item{ID: uuid.New(), Name: name, Description: description})
	if errors.Is(err, ErrDuplicateName) {
		return Item{}, httpx.Conflict("Resource already exists")
	}
	if err != nil {
		return Item{}, err
	}
	itemsCreated.Inc()

	// The item is already committed; a failed publish is logged, not
	// returned. For guaranteed delivery use a transactional outbox table.
	event := map[string]any{"id": item.ID, "name": item.Name, "created_at": item.CreatedAt}
	if err := s.events.Publish(ctx, events.TopicItemCreated, item.ID.String(), event); err != nil {
		slog.ErrorContext(ctx, "publishing item.created failed", "item_id", item.ID, "error", err)
	}
	return item, nil
}

func (s *Service) List(ctx context.Context, p httpx.Paging) (httpx.Paginated[Item], error) {
	rows, total, err := s.repo.List(ctx, p.PerPage, p.Offset())
	if err != nil {
		return httpx.Paginated[Item]{}, err
	}
	if rows == nil {
		rows = []Item{}
	}
	return httpx.Paginated[Item]{Items: rows, Total: total, Page: p.Page, PerPage: p.PerPage}, nil
}

func (s *Service) Get(ctx context.Context, id uuid.UUID) (Item, error) {
	item, err := s.repo.Get(ctx, id)
	if errors.Is(err, pgx.ErrNoRows) {
		return Item{}, httpx.NotFound("item %s not found", id)
	}
	return item, err
}
