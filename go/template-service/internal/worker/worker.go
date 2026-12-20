// Package worker runs periodic background jobs.
//
// Each job runs once at start, then every interval. Runs never overlap, a
// failed run is logged and retried at the next tick, and Run returns only
// after the current run finishes once ctx is cancelled. Jobs must be safe
// to repeat.
package worker

import (
	"context"
	"log/slog"
	"time"

	"github.com/prometheus/client_golang/prometheus"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/items"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/metrics"
)

// Run calls job every interval until ctx is cancelled.
func Run(ctx context.Context, name string, interval time.Duration, job func(context.Context) error) {
	ticker := time.NewTicker(interval)
	defer ticker.Stop()
	for {
		if err := job(ctx); err != nil && ctx.Err() == nil {
			slog.WarnContext(ctx, "worker run failed", "worker", name, "error", err)
		}
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
		}
	}
}

var itemsGauge = prometheus.NewGauge(prometheus.GaugeOpts{
	Name: "template_service_items",
	Help: "Items stored",
})

func init() { metrics.Registry.MustRegister(itemsGauge) }

// ItemsGauge is the example job: it refreshes a gauge with the number of items.
func ItemsGauge(repo items.Repository) func(context.Context) error {
	return func(ctx context.Context) error {
		n, err := repo.Count(ctx)
		if err != nil {
			return err
		}
		itemsGauge.Set(float64(n))
		return nil
	}
}
