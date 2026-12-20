# Running template-service

This runbook covers how to build, deploy and operate the service. For what is in it, see the [README](../README.md).

- [What you are running](#what-you-are-running)
- [1. Build the image](#1-build-the-image)
- [2. Try it locally](#2-try-it-locally)
- [3. Deploy](#3-deploy)
- [Operations](#operations)
- [Troubleshooting](#troubleshooting)

## What you are running

One Node process, one HTTP port (8080 in the image).

| Path | Who calls it | Auth |
|---|---|---|
| `/api/v1/*` | Other services | `X-API-KEY` or `Authorization: Bearer` |
| `/health`, `/livez` | Kubernetes liveness probe | None |
| `/ready`, `/readyz` | Kubernetes readiness probe | None |
| `/metrics` | Prometheus | None. Keep it off the public gateway |
| `/swagger-ui`, `/swagger-ui-json` | People | None. Keep it off the public gateway |

Things to know before deploying:

- **Migrations run at container start.** [docker-entrypoint.sh](../docker-entrypoint.sh) runs `prisma migrate deploy` before the service starts. It takes a database lock, so several replicas starting together are safe. With many replicas, run migrations from a Kubernetes Job or init container instead and set `DATABASE_RUN_MIGRATIONS=false` on the service.
- **Liveness never checks dependencies.** A Postgres outage makes `/ready` fail (traffic stops) but does not restart pods.
- **Kafka is optional.** Without `KAFKA_BROKERS`, events are logged instead of published. With it, the producer connects in the background: the service starts even when the broker is down, and `/ready` reports `kafka` until it connects.
- **Events are published after the database commit.** A failed publish is logged, not returned to the caller. If every event must be delivered, add a transactional outbox table.

## 1. Build the image

```sh
docker build -t REGISTRY/template-service:0.1.0 .
docker push REGISTRY/template-service:0.1.0
```

The image runs as the non-root `node` user with `tini` as PID 1, so SIGTERM reaches Node. It logs JSON (`LOG_FORMAT=json`). If your nodes are `amd64` and you build on an Apple Silicon Mac, add `--platform linux/amd64`.

## 2. Try it locally

```sh
make up                       # service + Postgres + Redpanda
curl -s localhost:8100/ready  # {"status":"ready","checks":{"postgres":"ok","kafka":"ok"}}
```

To watch events, consume the topic from Redpanda:

```sh
docker compose exec redpanda rpk topic consume template-service.item.created
```

## 3. Deploy

Required environment:

| Variable | Notes |
|---|---|
| `DATABASE_URL` | From a secret |
| `SERVICE_API_KEY` | From a secret |
| `DATABASE_SCHEMA` | Defaults to `template_service` |
| `KAFKA_BROKERS` and, for managed Kafka, `KAFKA_SECURITY_PROTOCOL=sasl_ssl`, `KAFKA_SASL_*` | Credentials from a secret |

Probes for a Kubernetes Deployment:

```yaml
livenessProbe:
  httpGet: { path: /livez, port: 8080 }
  periodSeconds: 10
readinessProbe:
  httpGet: { path: /readyz, port: 8080 }
  periodSeconds: 5
terminationGracePeriodSeconds: 30
```

Set `SHUTDOWN_DRAIN_SECS` (for example 5) so that, on SIGTERM, readiness turns 503 and the load balancer stops routing to the pod before the HTTP server closes. Keep it below `terminationGracePeriodSeconds`.

## Operations

| Metric | Meaning |
|---|---|
| `http_requests_total{method,route,status}` | Requests. `route` is the pattern (`/api/v1/items/:id`), not the raw path |
| `http_request_duration_seconds` | Latency histogram, same labels |
| `kafka_messages_consumed_total{topic,outcome}` | `outcome="dlq"` means a message was dead-lettered |
| `template_service_items_created_total`, `template_service_items` | Examples from the items feature and the worker |

Dead-lettered messages go to `<topic>.dlq` with the original key and value, plus headers `x-dlq-error`, `x-dlq-source-topic`, `x-dlq-source-partition` and `x-dlq-source-offset`. To replay, fix the cause and produce them back to the source topic; handlers must be idempotent.

## Troubleshooting

| Symptom | Likely cause |
|---|---|
| Exits at start with `Invalid configuration:` | A required variable is missing or malformed. The message lists every problem |
| `/ready` shows `postgres: error ...` | Database unreachable or wrong credentials |
| `/ready` shows `kafka: error: producer not connected` | Broker unreachable, or TLS/SASL settings don't match the cluster |
| Container exits during `prisma migrate deploy` | A migration failed. Run `npx prisma migrate status` against the database to see which one |
| Messages appear in `<topic>.dlq` | Check the `x-dlq-error` header; fix and replay |
