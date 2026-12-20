package app

import (
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"regexp"
	"strings"
	"sync"
	"testing"

	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/api"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/config"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/items"
	"github.com/adeojoemmanuel/bluc-template-scaffold/go/template-service/internal/kit/probes"
)

const apiKey = "test-key"

// recordingPublisher keeps published events, standing in for Kafka.
type recordingPublisher struct {
	mu     sync.Mutex
	topics []string
}

func (p *recordingPublisher) Publish(_ context.Context, topic, _ string, _ any) error {
	p.mu.Lock()
	defer p.mu.Unlock()
	p.topics = append(p.topics, topic)
	return nil
}

type testServer struct {
	*httptest.Server
	events *recordingPublisher
	probes *probes.Probes
}

// newServer runs the full handler with storage in memory: no Postgres or Kafka.
func newServer(t *testing.T) *testServer {
	t.Helper()
	cfg, err := config.Load(func(k string) string {
		return map[string]string{"DATABASE_URL": "postgres://unused", "SERVICE_API_KEY": apiKey}[k]
	})
	if err != nil {
		t.Fatal(err)
	}
	events := &recordingPublisher{}
	p := probes.New(probes.Check{Name: "postgres", Fn: func(context.Context) error { return nil }})
	srv := httptest.NewServer(NewHandler(Deps{Config: cfg, Items: items.NewMemoryRepository(), Publisher: events, Probes: p}))
	t.Cleanup(srv.Close)
	return &testServer{srv, events, p}
}

type response struct {
	status int
	body   map[string]any
	raw    string
}

func (s *testServer) do(t *testing.T, method, path, body string, headers ...string) response {
	t.Helper()
	req, _ := http.NewRequest(method, s.URL+path, strings.NewReader(body))
	for i := 0; i+1 < len(headers); i += 2 {
		req.Header.Set(headers[i], headers[i+1])
	}
	res, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer res.Body.Close()
	raw, _ := io.ReadAll(res.Body)
	var parsed map[string]any
	_ = json.Unmarshal(raw, &parsed)
	return response{res.StatusCode, parsed, string(raw)}
}

func (s *testServer) authed(t *testing.T, method, path, body string) response {
	return s.do(t, method, path, body, "X-API-KEY", apiKey, "Content-Type", "application/json")
}

func TestProbes(t *testing.T) {
	s := newServer(t)
	for _, path := range []string{"/health", "/livez"} {
		if r := s.do(t, "GET", path, ""); r.status != 200 || r.body["status"] != "ok" {
			t.Errorf("%s: %d %s", path, r.status, r.raw)
		}
	}
	for _, path := range []string{"/ready", "/readyz"} {
		r := s.do(t, "GET", path, "")
		if r.status != 200 || r.raw != `{"status":"ready","checks":{"postgres":"ok"}}`+"\n" {
			t.Errorf("%s: %d %s", path, r.status, r.raw)
		}
	}

	s.probes.StartDraining()
	if r := s.do(t, "GET", "/readyz", ""); r.status != 503 || r.body["status"] != "shutting_down" {
		t.Errorf("draining: %d %s", r.status, r.raw)
	}
}

func TestMetricsUseRoutePatterns(t *testing.T) {
	s := newServer(t)
	s.authed(t, "GET", "/api/v1/items/00000000-0000-4000-8000-000000000000", "")
	r := s.do(t, "GET", "/metrics", "")
	if r.status != 200 || !strings.Contains(r.raw, `http_requests_total{method="GET",route="/api/v1/items/{id}",status="404"}`) {
		t.Fatalf("metrics missing route pattern:\n%s", r.raw)
	}
}

func TestAuth(t *testing.T) {
	s := newServer(t)
	if r := s.do(t, "GET", "/api/v1/items", ""); r.status != 401 || r.raw != `{"success":false,"error":"Missing or invalid API key"}`+"\n" {
		t.Errorf("missing key: %d %s", r.status, r.raw)
	}
	if r := s.do(t, "GET", "/api/v1/items", "", "X-API-KEY", "wrong"); r.status != 401 {
		t.Errorf("wrong key: %d", r.status)
	}
	if r := s.do(t, "GET", "/api/v1/items", "", "Authorization", "Bearer "+apiKey); r.status != 200 {
		t.Errorf("bearer: %d", r.status)
	}
}

func TestCreateGetList(t *testing.T) {
	s := newServer(t)

	created := s.authed(t, "POST", "/api/v1/items", `{"name":"  first  ","description":"one"}`)
	if created.status != 201 || created.body["success"] != true {
		t.Fatalf("create: %d %s", created.status, created.raw)
	}
	item := created.body["data"].(map[string]any)
	if item["name"] != "first" || item["description"] != "one" || item["created_at"] == nil {
		t.Fatalf("unexpected item: %v", item)
	}
	if len(s.events.topics) != 1 || s.events.topics[0] != "template-service.item.created" {
		t.Fatalf("event not published: %v", s.events.topics)
	}

	got := s.authed(t, "GET", "/api/v1/items/"+item["id"].(string), "")
	if got.status != 200 || got.raw != created.raw {
		t.Fatalf("get: %d %s", got.status, got.raw)
	}

	s.authed(t, "POST", "/api/v1/items", `{"name":"second"}`)
	page := s.authed(t, "GET", "/api/v1/items?page=1&per_page=1", "")
	data := page.body["data"].(map[string]any)
	first := data["items"].([]any)[0].(map[string]any)
	if data["total"] != 2.0 || data["per_page"] != 1.0 || first["name"] != "second" || first["description"] != nil {
		t.Fatalf("list: %s", page.raw)
	}
}

func TestErrors(t *testing.T) {
	s := newServer(t)
	s.authed(t, "POST", "/api/v1/items", `{"name":"dup"}`)

	cases := []struct {
		method, path, body string
		status             int
		message            string
	}{
		{"POST", "/api/v1/items", `{"name":"dup"}`, 409, "Resource already exists"},
		{"POST", "/api/v1/items", `{"name":"   "}`, 400, "name must not be empty"},
		{"POST", "/api/v1/items", `{}`, 400, "name must not be empty"},
		{"POST", "/api/v1/items", ``, 400, "request body must not be empty"},
		{"POST", "/api/v1/items", `{"name":"x","extra":1}`, 400, `unknown field "extra"`},
		{"POST", "/api/v1/items", `{"name":"x"}{}`, 400, "one JSON object"},
		{"GET", "/api/v1/items/00000000-0000-4000-8000-000000000000", "", 404, "item 00000000-0000-4000-8000-000000000000 not found"},
		{"GET", "/api/v1/items/not-a-uuid", "", 400, "id must be a UUID"},
		{"GET", "/api/v1/items?page=one", "", 400, "page must be an integer"},
		{"GET", "/nope", "", 404, "Not found"},
	}
	for _, c := range cases {
		r := s.authed(t, c.method, c.path, c.body)
		msg, _ := r.body["error"].(string)
		if r.status != c.status || r.body["success"] != false || !strings.Contains(msg, c.message) {
			t.Errorf("%s %s %s: got %d %s", c.method, c.path, c.body, r.status, r.raw)
		}
	}

	if r := s.authed(t, "GET", "/api/v1/items?page=0&per_page=500", ""); !strings.Contains(r.raw, `"page":1,"per_page":100`) {
		t.Errorf("paging not clamped: %s", r.raw)
	}
}

func TestServesOpenAPI(t *testing.T) {
	s := newServer(t)
	if r := s.do(t, "GET", "/openapi.yaml", ""); r.status != 200 || !strings.HasPrefix(r.raw, "openapi: 3.1.0") {
		t.Fatalf("openapi.yaml: %d", r.status)
	}
	if r := s.do(t, "GET", "/swagger-ui", ""); r.status != 200 || !strings.Contains(r.raw, "/openapi.yaml") {
		t.Fatalf("swagger-ui: %d", r.status)
	}
}

// TestOpenAPIListsEveryRoute keeps api/openapi.yaml in step with the routes:
// every /api/ route must be documented, and every documented path must exist.
func TestOpenAPIListsEveryRoute(t *testing.T) {
	routes := map[string]bool{}
	for _, line := range strings.Split(itemsRoutesSource(t), "\n") {
		if m := regexp.MustCompile(`mux\.Handle\("(\w+) (/api/[^"]+)"`).FindStringSubmatch(line); m != nil {
			routes[strings.ToLower(m[1])+" "+m[2]] = true
		}
	}
	documented := map[string]bool{}
	var path string
	for _, line := range strings.Split(string(api.OpenAPI), "\n") {
		if m := regexp.MustCompile(`^  (/api/\S+):$`).FindStringSubmatch(line); m != nil {
			path = m[1]
		} else if m := regexp.MustCompile(`^    (get|post|put|patch|delete):$`).FindStringSubmatch(line); m != nil && path != "" {
			documented[m[1]+" "+path] = true
		}
	}
	if len(routes) == 0 {
		t.Fatal("found no routes")
	}
	for r := range routes {
		if !documented[r] {
			t.Errorf("route %q is not in api/openapi.yaml", r)
		}
	}
	for d := range documented {
		if !routes[d] {
			t.Errorf("api/openapi.yaml documents %q, which has no route", d)
		}
	}
}
