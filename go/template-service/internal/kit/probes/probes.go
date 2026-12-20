// Package probes serves the Kubernetes liveness and readiness endpoints.
//
// Liveness (/health, /livez) only says the process is up. It never checks
// dependencies, so a database outage does not get every pod restarted.
// Readiness (/ready, /readyz) runs every registered check and turns 503
// once shutdown has started, so the load balancer stops sending traffic.
package probes

import (
	"context"
	"net/http"
	"sync"
	"sync/atomic"
	"time"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/httpx"
)

// Check is a dependency that must be reachable before the service takes traffic.
type Check struct {
	Name string
	Fn   func(ctx context.Context) error
}

const checkTimeout = 2 * time.Second

// Probes holds the readiness checks and the shutting-down flag.
type Probes struct {
	checks   []Check
	draining atomic.Bool
}

func New(checks ...Check) *Probes { return &Probes{checks: checks} }

// StartDraining makes readiness fail from now on.
func (p *Probes) StartDraining() { p.draining.Store(true) }

// Register adds the probe routes to mux.
func (p *Probes) Register(mux *http.ServeMux) {
	live := http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		httpx.WriteJSON(w, http.StatusOK, map[string]string{"status": "ok"})
	})
	mux.Handle("GET /health", live)
	mux.Handle("GET /livez", live)
	mux.HandleFunc("GET /ready", p.ready)
	mux.HandleFunc("GET /readyz", p.ready)
}

type readiness struct {
	Status string            `json:"status"`
	Checks map[string]string `json:"checks"`
}

func (p *Probes) ready(w http.ResponseWriter, r *http.Request) {
	if p.draining.Load() {
		httpx.WriteJSON(w, http.StatusServiceUnavailable, readiness{Status: "shutting_down", Checks: map[string]string{}})
		return
	}

	ctx, cancel := context.WithTimeout(r.Context(), checkTimeout)
	defer cancel()

	results := make(map[string]string, len(p.checks))
	var mu sync.Mutex
	var wg sync.WaitGroup
	for _, c := range p.checks {
		wg.Go(func() {
			result := "ok"
			if err := c.Fn(ctx); err != nil {
				result = "error: " + err.Error()
			}
			mu.Lock()
			results[c.Name] = result
			mu.Unlock()
		})
	}
	wg.Wait()

	status, code := "ready", http.StatusOK
	for _, res := range results {
		if res != "ok" {
			status, code = "not_ready", http.StatusServiceUnavailable
		}
	}
	httpx.WriteJSON(w, code, readiness{Status: status, Checks: results})
}
