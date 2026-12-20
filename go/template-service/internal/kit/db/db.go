// Package db opens the Postgres pool and runs migrations.
//
// Each service owns one Postgres schema (DATABASE_SCHEMA). Every pooled
// connection sets search_path to it, so queries and migrations use
// unqualified table names.
package db

import (
	"context"
	"fmt"
	"hash/fnv"
	"io/fs"
	"log/slog"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/jackc/pgx/v5/stdlib"
	"github.com/pressly/goose/v3"
	"github.com/pressly/goose/v3/lock"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/config"
)

// Open returns a pool whose connections use cfg.Schema. It does not wait
// for the database: readiness reports it instead.
func Open(ctx context.Context, cfg config.DatabaseConfig) (*pgxpool.Pool, error) {
	poolCfg, err := pgxpool.ParseConfig(cfg.URL)
	if err != nil {
		return nil, fmt.Errorf("parsing DATABASE_URL: %w", err)
	}
	poolCfg.MaxConns = cfg.MaxConns
	poolCfg.ConnConfig.RuntimeParams["search_path"] = cfg.Schema
	return pgxpool.NewWithConfig(ctx, poolCfg)
}

// Migrate creates the schema if needed and applies every pending migration
// in fsys (an FS rooted at the migrations directory). Migrations are
// append-only: never edit one that has shipped.
func Migrate(ctx context.Context, pool *pgxpool.Pool, schema string, fsys fs.FS) error {
	if _, err := pool.Exec(ctx, "CREATE SCHEMA IF NOT EXISTS "+pgx.Identifier{schema}.Sanitize()); err != nil {
		return fmt.Errorf("creating schema %s: %w", schema, err)
	}

	// An advisory lock per schema: replicas of this service migrate one at a
	// time, without blocking other services that share the database.
	locker, err := lock.NewPostgresSessionLocker(lock.WithLockID(lockID(schema)))
	if err != nil {
		return err
	}

	sqlDB := stdlib.OpenDBFromPool(pool)
	defer func() { _ = sqlDB.Close() }()

	provider, err := goose.NewProvider(goose.DialectPostgres, sqlDB, fsys,
		goose.WithDisableGlobalRegistry(true),
		goose.WithSessionLocker(locker),
	)
	if err != nil {
		return fmt.Errorf("loading migrations: %w", err)
	}
	results, err := provider.Up(ctx)
	for _, r := range results {
		slog.InfoContext(ctx, "applied migration", "file", r.Source.Path, "duration", r.Duration)
	}
	if err != nil {
		return fmt.Errorf("applying migrations: %w", err)
	}
	return nil
}

// Ping is the readiness check for the pool.
func Ping(pool *pgxpool.Pool) func(ctx context.Context) error {
	return func(ctx context.Context) error { return pool.Ping(ctx) }
}

func lockID(schema string) int64 {
	h := fnv.New64a()
	_, _ = h.Write([]byte("goose:" + schema))
	return int64(h.Sum64() >> 1) // keep it positive
}
