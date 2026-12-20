// Package app wires the service together. NewHandler builds the HTTP API
// from its dependencies (tests pass in-memory ones); Run starts everything
// against real Postgres and Kafka and stops it cleanly.
package app

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"net"
	"net/http"
	"strconv"
	"sync"
	"time"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/api"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/config"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/consumer"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/events"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/items"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/db"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/httpx"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/kafka"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/metrics"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/probes"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/worker"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/migrations"
)

// Deps are what the HTTP API needs. Add your feature's dependencies here.
type Deps struct {
	Config    *config.Config
	Items     items.Repository
	Publisher events.Publisher
	Probes    *probes.Probes
}

// NewHandler builds the full HTTP handler: probes, metrics, OpenAPI and the API.
func NewHandler(d Deps) http.Handler {
	mux := http.NewServeMux()

	d.Probes.Register(mux)
	if d.Config.MetricsEnabled {
		mux.Handle("GET /metrics", metrics.Handler())
	}
	mux.HandleFunc("GET /openapi.yaml", func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "application/yaml")
		_, _ = w.Write(api.OpenAPI)
	})
	mux.HandleFunc("GET /swagger-ui", func(w http.ResponseWriter, _ *http.Request) {
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		_, _ = w.Write(api.SwaggerUI)
	})

	auth := func(h http.Handler) http.Handler { return httpx.RequireAPIKey(d.Config.APIKey, h) }
	items.Routes(mux, items.NewService(d.Items, d.Publisher), auth)

	// Unknown paths get the error envelope rather than Go's text 404.
	mux.HandleFunc("/", func(w http.ResponseWriter, _ *http.Request) {
		httpx.Fail(w, http.StatusNotFound, "Not found")
	})

	return metrics.Middleware(mux, httpx.Recover(withTimeout(d.Config.HTTP.RequestTimeout, mux)))
}

// withTimeout bounds each request's context, so database calls give up.
func withTimeout(d time.Duration, next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		ctx, cancel := context.WithTimeout(r.Context(), d)
		defer cancel()
		next.ServeHTTP(w, r.WithContext(ctx))
	})
}

// Run starts the service and blocks until ctx is cancelled (SIGTERM), then
// shuts down in order: readiness fails, drain, HTTP server, consumer and
// worker, Kafka, database.
func Run(ctx context.Context, cfg *config.Config) error {
	pool, err := db.Open(ctx, cfg.Database)
	if err != nil {
		return err
	}
	defer pool.Close()

	if cfg.Database.RunMigrations {
		if err := db.Migrate(ctx, pool, cfg.Database.Schema, migrations.FS); err != nil {
			return err
		}
	}

	checks := []probes.Check{{Name: "postgres", Fn: db.Ping(pool)}}
	var publisher events.Publisher = events.LogPublisher{}
	var producer *kafka.Producer
	if cfg.Kafka != nil {
		if producer, err = kafka.NewProducer(cfg.Kafka); err != nil {
			return err
		}
		publisher = events.NewKafka(producer)
		checks = append(checks, probes.Check{Name: "kafka", Fn: producer.Ping})
	}

	repo := items.NewPostgresRepository(pool)
	p := probes.New(checks...)
	srv := &http.Server{
		Addr:              net.JoinHostPort("", strconv.Itoa(cfg.HTTP.Port)),
		Handler:           NewHandler(Deps{Config: cfg, Items: repo, Publisher: publisher, Probes: p}),
		ReadHeaderTimeout: 10 * time.Second,
		// Longer than a typical load balancer idle timeout, so the LB closes idle connections first.
		IdleTimeout: 65 * time.Second,
	}

	// Background work stops when bgCtx is cancelled, after the HTTP server.
	bgCtx, stopBackground := context.WithCancel(context.WithoutCancel(ctx))
	defer stopBackground()
	var bg sync.WaitGroup

	bg.Go(func() { worker.Run(bgCtx, "items-gauge", cfg.WorkerInterval, worker.ItemsGauge(repo)) })

	if cfg.Kafka != nil && len(cfg.Kafka.ConsumeTopics) > 0 {
		c, err := kafka.NewConsumer(cfg.Kafka, producer, consumer.ItemEvents(repo))
		if err != nil {
			return err
		}
		slog.Info("consuming", "topics", cfg.Kafka.ConsumeTopics, "group", cfg.Kafka.GroupID)
		bg.Go(func() { c.Run(bgCtx) })
	}

	serveErr := make(chan error, 1)
	go func() {
		slog.Info("listening", "port", cfg.HTTP.Port, "swagger_ui", "/swagger-ui")
		serveErr <- srv.ListenAndServe()
	}()

	select {
	case err := <-serveErr:
		stopBackground()
		bg.Wait()
		return fmt.Errorf("HTTP server: %w", err)
	case <-ctx.Done():
	}

	slog.Info("shutting down", "drain", cfg.ShutdownDrain)
	p.StartDraining()
	time.Sleep(cfg.ShutdownDrain)

	// ctx is already cancelled; keep its values but give shutdown its own deadline.
	shutdownCtx, cancel := context.WithTimeout(context.WithoutCancel(ctx), cfg.ShutdownWait)
	defer cancel()
	if err := srv.Shutdown(shutdownCtx); err != nil && !errors.Is(err, http.ErrServerClosed) {
		slog.Warn("HTTP shutdown incomplete", "error", err)
	}

	stopBackground()
	waited := make(chan struct{})
	go func() { bg.Wait(); close(waited) }()
	select {
	case <-waited:
	case <-shutdownCtx.Done():
		slog.Warn("background work did not stop in time")
	}

	if producer != nil {
		producer.Close(shutdownCtx)
	}
	slog.Info("stopped")
	return nil
}
