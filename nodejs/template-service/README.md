# template-service

A standalone Bluchain NestJS service: one npm project with everything it needs, including its runtime in [src/kit/](src/kit/) (config, HTTP errors and auth, Postgres, Kafka, probes, metrics, shutdown). It is the Node counterpart of [rust/template-service](../../rust/template-service/): same endpoints, response envelope, environment variables and local infrastructure. Replace the `items` example with your service's domain.

```
package.json  package-lock.json   the project, with every dependency locked
src/config/                       environment parsing and validation (zod)
src/kit/                          runtime: errors, auth, Postgres, Kafka, probes, metrics, retry, shutdown
src/items/                        example feature: controller, service, repository, DTOs
src/events/  src/consumer/        outbound events, and an example Kafka consumer
src/worker/                       example background worker
prisma/                           schema and SQL migrations
test/                             HTTP tests, plus Postgres tests that run when TEST_DATABASE_URL is set
docs/running.md                   build, deploy, operate
Dockerfile  docker-compose.yml  Makefile
```

## What you get

| Concern | Where | Notes |
|---|---|---|
| Config | [src/config/config.ts](src/config/config.ts) | Every variable is validated at startup; the service refuses to start and lists every problem. Values come from env vars or `.env` |
| HTTP API | [src/items/](src/items/) | `/api/v1/*` needs `X-API-KEY` (or `Authorization: Bearer`). Swagger UI is at `/swagger-ui`, the JSON at `/swagger-ui-json` |
| Probes and metrics | [src/kit/health/](src/kit/health/), [src/kit/metrics/](src/kit/metrics/) | `/health` and `/livez` (liveness), `/ready` and `/readyz` (readiness: Postgres, plus Kafka when configured), `/metrics` (Prometheus) |
| Database | [src/kit/db/](src/kit/db/), [prisma/](prisma/) | Prisma 7 over node-postgres, in the `template_service` schema. Migrations are plain SQL in `prisma/migrations` |
| Events | [src/events/events.ts](src/events/events.ts) | Kafka when `KAFKA_BROKERS` is set; otherwise events are logged |
| Consumer | [src/consumer/](src/consumer/) | Runs when `TEMPLATE_SERVICE_CONSUME_TOPICS` is set. Failing messages are retried, then sent to `<topic>.dlq` |
| Background work | [src/worker/](src/worker/) | Ticks never overlap; shutdown waits for the running tick |
| Errors | [src/kit/http/exception.filter.ts](src/kit/http/exception.filter.ts) | Standard `{success, data, error}` envelope. Database and internal errors are never shown to callers |
| Container | [Dockerfile](Dockerfile) | Runs migrations, then the service, as a non-root user |

## Run locally

Needs Node 22.12 or later, and Docker for Postgres and Redpanda.

```bash
npm ci                        # also generates the Prisma client
make infra                    # Postgres + Redpanda in Docker
cp .env.example .env
make run                      # applies migrations, then starts with reload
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
make test        # unit and HTTP tests: no database needed
make test-db     # starts Postgres and adds the Postgres round-trip tests
make lint        # tsc, ESLint and Prettier
```

The HTTP tests run the whole app with an in-memory repository ([test/support/](test/support/)). The Postgres tests migrate a fresh schema per run and drop it afterwards.

## Change the database

1. Edit [prisma/schema.prisma](prisma/schema.prisma).
2. `npm run migrate:new -- add_something` writes a new SQL migration from the change (it needs `DATABASE_URL`). Review the SQL.
3. `npm run prisma:generate` updates the typed client in `src/generated/` (not committed; `npm ci` regenerates it).

Migrations are append-only: never edit one that has shipped.

## Add a feature

Create a module next to [src/items/](src/items/) and add it to `imports` in [src/app.module.ts](src/app.module.ts). The kit is global, so `PrismaService`, `EventPublisher`, `ApiKeyGuard` and `APP_CONFIG` can be injected anywhere without importing it. Put storage behind an abstract repository class, as `ItemsRepository` does, so HTTP tests can run without Postgres.

## Configuration

See [.env.example](.env.example) for every variable. Service-specific variables use the `TEMPLATE_SERVICE_` prefix. For deployment, see [docs/running.md](docs/running.md).
