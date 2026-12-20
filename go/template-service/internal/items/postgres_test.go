package items

import (
	"context"
	"errors"
	"fmt"
	"os"
	"testing"

	"github.com/google/uuid"
	"github.com/jackc/pgx/v5"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/config"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/db"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/migrations"
)

// newPostgres migrates a fresh schema and drops it after the test. It skips
// unless TEST_DATABASE_URL is set (`make test-db` sets it).
func newPostgres(t *testing.T) *PostgresRepository {
	t.Helper()
	url := os.Getenv("TEST_DATABASE_URL")
	if url == "" {
		t.Skip("TEST_DATABASE_URL not set")
	}
	ctx := context.Background()
	schema := fmt.Sprintf("test_%s", uuid.NewString()[:8])
	pool, err := db.Open(ctx, config.DatabaseConfig{URL: url, Schema: schema, MaxConns: 4})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() {
		_, _ = pool.Exec(context.Background(), "DROP SCHEMA IF EXISTS "+pgx.Identifier{schema}.Sanitize()+" CASCADE")
		pool.Close()
	})
	if err := db.Migrate(ctx, pool, schema, migrations.FS); err != nil {
		t.Fatal(err)
	}
	// Migrating again is a no-op.
	if err := db.Migrate(ctx, pool, schema, migrations.FS); err != nil {
		t.Fatal(err)
	}
	if err := db.Ping(pool)(ctx); err != nil {
		t.Fatal(err)
	}
	return NewPostgresRepository(pool)
}

func TestPostgresRoundTrip(t *testing.T) {
	repo := newPostgres(t)
	ctx := context.Background()
	desc := "bee"

	a, err := repo.Insert(ctx, Item{ID: uuid.New(), Name: "a"})
	if err != nil {
		t.Fatal(err)
	}
	b, err := repo.Insert(ctx, Item{ID: uuid.New(), Name: "b", Description: &desc})
	if err != nil {
		t.Fatal(err)
	}
	if a.CreatedAt.IsZero() || b.Description == nil || *b.Description != "bee" {
		t.Fatalf("insert returned %+v %+v", a, b)
	}

	got, err := repo.Get(ctx, a.ID)
	if err != nil || got.ID != a.ID || got.Description != nil {
		t.Fatalf("get: %+v %v", got, err)
	}
	if _, err := repo.Get(ctx, uuid.New()); !errors.Is(err, pgx.ErrNoRows) {
		t.Fatalf("get missing: %v", err)
	}

	rows, total, err := repo.List(ctx, 1, 0)
	if err != nil || total != 2 || len(rows) != 1 || rows[0].ID != b.ID {
		t.Fatalf("list: %+v %d %v", rows, total, err)
	}
	if n, err := repo.Count(ctx); err != nil || n != 2 {
		t.Fatalf("count: %d %v", n, err)
	}
}

func TestPostgresRejectsDuplicateName(t *testing.T) {
	repo := newPostgres(t)
	ctx := context.Background()
	if _, err := repo.Insert(ctx, Item{ID: uuid.New(), Name: "unique"}); err != nil {
		t.Fatal(err)
	}
	if _, err := repo.Insert(ctx, Item{ID: uuid.New(), Name: "unique"}); !errors.Is(err, ErrDuplicateName) {
		t.Fatalf("want ErrDuplicateName, got %v", err)
	}
}
