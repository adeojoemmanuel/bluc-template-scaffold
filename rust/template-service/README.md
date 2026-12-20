# template-service

A standalone Bluchain Rust service: one Cargo crate with everything it needs, including its runtime in [src/kit/](src/kit/) (config, telemetry, HTTP, Postgres, Kafka, shutdown). It was created by `bluc new-service`. Replace the `items` example with your service's domain.

```
Cargo.toml  Cargo.lock     the crate, with every dependency pinned here
src/                       config, routes, OpenAPI, worker, Kafka consumer and events
src/kit/                   runtime: config, telemetry, HTTP server, errors, Postgres, Kafka, shutdown, retry
migrations/                SQLx migrations, embedded and run at startup
tests/                     HTTP tests, plus a Postgres test that runs when TEST_DATABASE_URL is set
Dockerfile  docker-compose.yml  Makefile  .github/workflows/ci.yml
```

## What you get

| Concern | Where | Notes |
|---|---|---|
| Config | [src/config.rs](src/config.rs) | `AppConfig` embeds the kit's `KitConfig` (HTTP, logs, metrics, shutdown). All values come from env vars or `.env` |
| HTTP API | [src/routes/](src/routes/) | `/api/v1/*` needs `X-API-KEY` (or `Authorization: Bearer`). Swagger UI is at `/swagger-ui` |
| Probes and metrics | [src/kit/http/](src/kit/http/) | `/health` and `/livez` (liveness), `/ready` and `/readyz` (readiness: Postgres, plus Kafka when configured), `/metrics` (Prometheus) |
| Database | [src/db/](src/db/), [migrations/](migrations/) | Postgres in the `template_service` schema. Migrations are embedded in the binary and run on startup |
| Events | [src/events.rs](src/events.rs) | Kafka when `KAFKA_BROKERS` is set; otherwise events are logged |
| Consumer | [src/consumer.rs](src/consumer.rs) | Runs when `TEMPLATE_SERVICE_CONSUME_TOPICS` is set. Failing messages are retried, then sent to `<topic>.dlq` |
| Background work | [src/worker.rs](src/worker.rs) | `Shutdown::spawn_periodic`. Stops cleanly on SIGTERM |
| Errors | [src/kit/error.rs](src/kit/error.rs) | Standard `{success, data, error}` envelope. Database errors are never shown to callers |
| Container | [Dockerfile](Dockerfile) | `make image` or `docker build -t bluchain-template-service .` |

## Run locally

```bash
make infra                    # Postgres + Redpanda in Docker
cp .env.example .env
cargo run                     # reads .env from this directory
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
make test        # cargo test: no database needed
make test-db     # starts Postgres and adds the Postgres round-trip test
make lint        # rustfmt + clippy -D warnings
```

## Image

```bash
make image       # bluchain-template-service:local
```

For managed Kafka with TLS/SASL, build with the `kafka-tls` feature (`docker build --build-arg CARGO_FEATURES=kafka-tls .`).

## Configuration

See [.env.example](.env.example) for every variable. Service-specific variables use the `TEMPLATE_SERVICE_` prefix.
