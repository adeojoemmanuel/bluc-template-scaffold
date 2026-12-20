# template-service

A standalone Bluchain Go service: one Go module with everything it needs, including its runtime in [internal/kit/](internal/kit/) (HTTP conventions, Postgres, Kafka, probes, metrics, retry). It is the Go counterpart of [rust/template-service](../../rust/template-service/) and [nodejs/template-service](../../nodejs/template-service/): same endpoints, response envelope, environment variables and local infrastructure. Replace the `items` example with your service's domain.

```
go.mod  go.sum                  the module, with every dependency pinned
cmd/template-service/           main: loads config, sets up logging, runs the app
internal/config/                environment parsing and validation
internal/app/                   wiring: the HTTP handler, startup and shutdown
internal/kit/                   runtime: httpx (envelope, errors, auth), db, kafka, probes, metrics, retry
internal/items/                 example feature: handlers, service, repository (Postgres and in-memory)
internal/events/  internal/consumer/  internal/worker/
migrations/                     SQL migrations, embedded in the binary and run at startup
api/                            OpenAPI document and Swagger UI page, embedded
docs/running.md                 build, deploy, operate
Dockerfile  docker-compose.yml  Makefile  .golangci.yml
```

## What you get

| Concern | Where | Notes |
|---|---|---|
| Config | [internal/config/](internal/config/) | Every variable is validated at startup; the service refuses to start and lists every problem. Values come from env vars or `.env` |
| HTTP API | [internal/items/](internal/items/) | Standard-library routing (`net/http`). `/api/v1/*` needs `X-API-KEY` (or `Authorization: Bearer`). Swagger UI is at `/swagger-ui`, the document at `/openapi.yaml` |
| Probes and metrics | [internal/kit/probes/](internal/kit/probes/), [internal/kit/metrics/](internal/kit/metrics/) | `/health` and `/livez` (liveness), `/ready` and `/readyz` (readiness: Postgres, plus Kafka when configured), `/metrics` (Prometheus) |
| Database | [internal/kit/db/](internal/kit/db/), [migrations/](migrations/) | pgx, in the `template_service` schema. goose migrations are embedded and run on startup, one replica at a time |
| Events | [internal/events/](internal/events/) | Kafka (franz-go, pure Go) when `KAFKA_BROKERS` is set; otherwise events are logged |
| Consumer | [internal/consumer/](internal/consumer/) | Runs when `TEMPLATE_SERVICE_CONSUME_TOPICS` is set. Failing messages are retried, then sent to `<topic>.dlq` |
| Background work | [internal/worker/](internal/worker/) | Runs never overlap; shutdown waits for the current run |
| Errors | [internal/kit/httpx/errors.go](internal/kit/httpx/errors.go) | Standard `{success, data, error}` envelope. Database and internal errors are never shown to callers |
| Logs | `log/slog` | Text locally, JSON in the image (`LOG_FORMAT=json`) |
| Container | [Dockerfile](Dockerfile) | Static binary on distroless, non-root. `template-service healthcheck` is the Docker health check |

## Run locally

Needs Go 1.26, and Docker for Postgres and Redpanda.

```bash
make infra                    # Postgres + Redpanda in Docker
cp .env.example .env
make run                      # migrates, then serves on :8100
```

```bash
curl localhost:8100/health
curl localhost:8100/ready
curl localhost:8100/metrics
curl -H 'X-API-KEY: local-dev-key' -H 'content-type: application/json' \
     -d '{"name":"first"}' localhost:8100/api/v1/items
```

To run the service in Docker too: `docker compose up --build` (or `make up`).

## Test

```bash
make test        # unit and HTTP tests with the race detector: no database needed
make test-db     # starts Postgres and adds the Postgres round-trip tests
make lint        # go vet and golangci-lint
```

The HTTP tests run the whole handler with an in-memory repository ([internal/app/app_test.go](internal/app/app_test.go)). The Postgres tests migrate a fresh schema per test and drop it afterwards. `TestOpenAPIListsEveryRoute` fails when [api/openapi.yaml](api/openapi.yaml) and the registered `/api/` routes drift apart.

## Change the database

1. `make migration name=add_something` adds the next numbered file in [migrations/](migrations/).
2. Write the `-- +goose Up` (and `-- +goose Down`) SQL, and update the repository code.
3. `make test-db`. Migrations run on the next start.

Migrations are append-only: never edit one that has shipped.

## Add a feature

Create a package next to [internal/items/](internal/items/) with a `Routes(mux, svc, auth)` function, add its dependencies to `Deps` and call it in [internal/app/app.go](internal/app/app.go), and document its routes in [api/openapi.yaml](api/openapi.yaml). Put storage behind an interface, as `items.Repository` does, so HTTP tests run without Postgres. Add the feature's handler file to the list in [internal/app/routes_test.go](internal/app/routes_test.go) so the OpenAPI check covers it.

## Configuration

See [.env.example](.env.example) for every variable. Service-specific variables use the `TEMPLATE_SERVICE_` prefix. For deployment, see [docs/running.md](docs/running.md).
