// Package items is the example feature: an HTTP API over a Postgres table
// that publishes an event when an item is created. Replace it with your
// service's domain.
package items

import (
	"context"
	"errors"
	"slices"
	"strings"
	"sync"
	"time"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgxpool"
)

// Item is one stored item. JSON is snake_case, like the other templates.
type Item struct {
	ID          uuid.UUID `json:"id"`
	Name        string    `json:"name"`
	Description *string   `json:"description"`
	CreatedAt   time.Time `json:"created_at"`
}

// ErrDuplicateName is returned by Insert when the name is taken.
var ErrDuplicateName = errors.New("an item with this name exists")

// Repository stores items. The service depends on this interface, so HTTP
// tests use MemoryRepository and need no database.
type Repository interface {
	Insert(ctx context.Context, item Item) (Item, error)
	// List returns one page, newest first, and the total count.
	List(ctx context.Context, limit, offset int) ([]Item, int64, error)
	// Get returns pgx.ErrNoRows when there is no such item.
	Get(ctx context.Context, id uuid.UUID) (Item, error)
	Count(ctx context.Context) (int64, error)
}

// PostgresRepository stores items in the service's schema.
type PostgresRepository struct{ pool *pgxpool.Pool }

func NewPostgresRepository(pool *pgxpool.Pool) *PostgresRepository {
	return &PostgresRepository{pool: pool}
}

const columns = "id, name, description, created_at"

func (r *PostgresRepository) Insert(ctx context.Context, item Item) (Item, error) {
	row := r.pool.QueryRow(ctx,
		`INSERT INTO items (id, name, description) VALUES ($1, $2, $3) RETURNING `+columns,
		item.ID, item.Name, item.Description)
	out, err := scan(row)
	var pgErr *pgconn.PgError
	if errors.As(err, &pgErr) && pgErr.Code == "23505" {
		return Item{}, ErrDuplicateName
	}
	return out, err
}

func (r *PostgresRepository) List(ctx context.Context, limit, offset int) ([]Item, int64, error) {
	var total int64
	if err := r.pool.QueryRow(ctx, `SELECT count(*) FROM items`).Scan(&total); err != nil {
		return nil, 0, err
	}
	rows, err := r.pool.Query(ctx,
		`SELECT `+columns+` FROM items ORDER BY created_at DESC, id LIMIT $1 OFFSET $2`, limit, offset)
	if err != nil {
		return nil, 0, err
	}
	items, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (Item, error) { return scan(row) })
	return items, total, err
}

func (r *PostgresRepository) Get(ctx context.Context, id uuid.UUID) (Item, error) {
	return scan(r.pool.QueryRow(ctx, `SELECT `+columns+` FROM items WHERE id = $1`, id))
}

func (r *PostgresRepository) Count(ctx context.Context) (int64, error) {
	var n int64
	err := r.pool.QueryRow(ctx, `SELECT count(*) FROM items`).Scan(&n)
	return n, err
}

func scan(row pgx.Row) (Item, error) {
	var it Item
	err := row.Scan(&it.ID, &it.Name, &it.Description, &it.CreatedAt)
	it.CreatedAt = it.CreatedAt.UTC() // API timestamps are UTC, like the other templates
	return it, err
}

// MemoryRepository keeps items in memory, with the same unique-name rule as
// Postgres. For tests.
type MemoryRepository struct {
	mu    sync.Mutex
	items []Item
}

func NewMemoryRepository() *MemoryRepository { return &MemoryRepository{} }

func (m *MemoryRepository) Insert(_ context.Context, item Item) (Item, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, it := range m.items {
		if it.Name == item.Name {
			return Item{}, ErrDuplicateName
		}
	}
	// Strictly increasing timestamps keep "newest first" deterministic.
	item.CreatedAt = time.Now().UTC()
	if n := len(m.items); n > 0 && !item.CreatedAt.After(m.items[n-1].CreatedAt) {
		item.CreatedAt = m.items[n-1].CreatedAt.Add(time.Microsecond)
	}
	m.items = append(m.items, item)
	return item, nil
}

func (m *MemoryRepository) List(_ context.Context, limit, offset int) ([]Item, int64, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	sorted := slices.Clone(m.items)
	slices.SortFunc(sorted, func(a, b Item) int {
		if c := b.CreatedAt.Compare(a.CreatedAt); c != 0 {
			return c
		}
		return strings.Compare(a.ID.String(), b.ID.String())
	})
	start := min(offset, len(sorted))
	end := min(start+limit, len(sorted))
	return sorted[start:end], int64(len(sorted)), nil
}

func (m *MemoryRepository) Get(_ context.Context, id uuid.UUID) (Item, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	for _, it := range m.items {
		if it.ID == id {
			return it, nil
		}
	}
	return Item{}, pgx.ErrNoRows
}

func (m *MemoryRepository) Count(_ context.Context) (int64, error) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return int64(len(m.items)), nil
}
