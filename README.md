# bluc-template-scaffold

Starting points for new Bluchain projects. Each template is a standalone project: copy its folder, rename it, and replace the example code with your own.

| Template | Use it for | Stack |
|---|---|---|
| [rust/template-service](rust/template-service/) | A backend service in Rust | Axum, SQLx (Postgres), Kafka, Prometheus, OpenAPI |
| [rust/template-package](rust/template-package/) | A shared Rust library crate, used as a git dependency | serde, Tokio (optional) |
| [nodejs/template-service](nodejs/template-service/) | A backend service in Node.js | NestJS 12, Prisma 7 (Postgres), kafkajs, Prometheus, Swagger |
| [nodejs/template-package](nodejs/template-package/) | A shared TypeScript library published to npm | tsup (ESM and CommonJS), Vitest |

## The two service templates

The Rust and Node.js services work the same way, so a team can choose either language and deploy it the same way:

- **Same API conventions.** `/api/v1/*` requires `X-API-KEY` or `Authorization: Bearer`. Every response uses the `{ "success": bool, "data"?: T, "error"?: string }` envelope.
- **Same operational endpoints.** `/health` and `/livez` for liveness, `/ready` and `/readyz` for readiness, `/metrics` for Prometheus.
- **Same configuration.** The same environment variables (`DATABASE_URL`, `SERVICE_API_KEY`, `KAFKA_BROKERS`, ...), with service-specific ones prefixed `TEMPLATE_SERVICE_`.
- **Same local setup.** `make infra` starts Postgres and Redpanda in Docker, and `make test` runs the tests without them.
- **Same example feature.** An `items` API that writes to Postgres, publishes an event, consumes it with retries and a dead-letter topic, and runs a background worker.

Each template's README covers how to run, test and change it.

## Starting a new project

1. Copy the template folder to its new home, for example `cp -r nodejs/template-service ../my-service`.
2. Rename `template-service` (or `template_service`, `TEMPLATE_SERVICE_`, `template-package`, `template_package`, `@bluchain/template-package`) everywhere in the copy.
3. Replace the `items` example (or the package's helpers) with your own code, and update the README.

The two package templates ship the same example helpers in each language: `retry` with exponential backoff, and types for the `{success, data, error}` envelope.

## CI

Each template has its own workflow in [.github/workflows/](.github/workflows/). It runs only when files in that template's folder change.

| Workflow | Runs |
|---|---|
| `template-service-ci.yml` | Rust service: rustfmt, clippy, tests with Postgres, image build |
| `rust-template-package-ci.yml` | Rust crate: rustfmt, clippy and tests with all features and none, docs, build on Rust 1.85 |
| `rust-template-package-release.yml` | Checks a `rust-template-package-v<version>` tag matches Cargo.toml and passes every check |
| `nodejs-template-service-ci.yml` | Node.js service: lint, tests with Postgres, image build |
| `nodejs-template-package-ci.yml` | Package: lint, tests on Node 22 and 24, build, packaging checks |
| `nodejs-template-package-release.yml` | Publishes the package when a `template-package-v<version>` tag is pushed |

## Adding a template

Put it under a folder named for its language (`rust/`, `nodejs/`, ...). Give it a README and its own `.gitignore`, add a CI workflow scoped to its path, and add a row to the table above.
