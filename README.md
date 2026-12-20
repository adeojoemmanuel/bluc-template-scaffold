# bluc-template-scaffold

Templates for new Bluchain services and shared packages, one set per language. Each template is a standalone project with its own README, tests and CI.

| Template | What it is | Stack |
|---|---|---|
| [rust/template-service](rust/template-service/) | Backend service | Axum, SQLx (Postgres), Kafka, Prometheus, OpenAPI |
| [rust/template-package](rust/template-package/) | Library crate, used as a git dependency | serde, Tokio (optional) |
| [nodejs/template-service](nodejs/template-service/) | Backend service | NestJS 12, Prisma 7 (Postgres), kafkajs, Prometheus, Swagger |
| [nodejs/template-package](nodejs/template-package/) | Library published to npm | tsup (ESM and CommonJS), Vitest |
| [go/template-service](go/template-service/) | Backend service | net/http, pgx (Postgres), goose, franz-go (Kafka), Prometheus, slog |
| [go/template-package](go/template-package/) | Go module, fetched with `go get` at a tag | Standard library only |

All service templates behave the same way, and so do all package templates (see [What every template must provide](#what-every-template-must-provide)). A team can pick any language and deploy and operate the result the same way.

## Adding a template or package

To add a template for a new language, or a new kind of template for an existing language:

1. **Create the folder** `<language>/<template-name>/`, following the [naming conventions](#naming-conventions). Start from the closest existing template in another language and port it, so the behaviour stays the same.
2. **Meet the contract** in [What every template must provide](#what-every-template-must-provide): the shared behaviour, the required files, and the standard `make` targets.
3. **Add CI** in [.github/workflows/](.github/workflows/):
   - `<language>-<template-name>-ci.yml`, triggered only by changes under `<language>/<template-name>/**` and to the workflow file itself, with `defaults.run.working-directory` set to the template folder.
   - For a package, also `<language>-<template-name>-release.yml`, triggered by its release tag. It checks that the tag matches the version in the manifest (or the changelog, where there is no manifest version) and runs every check again.
4. **Verify it locally.** `make lint` and `make test` must pass. For a service, also run `make test-db` and call the running service with the requests in its README.
5. **Update this README:** add a row to the template table and to the [CI](#ci) table.

## Naming conventions

Templates use the placeholder name `template-service` or `template-package` everywhere. A project created from a template replaces every form of that name with its own (for example `payments`).

### Folders and files

| Thing | Convention | Example |
|---|---|---|
| Language folder | Lowercase name of the language or runtime | `rust/`, `nodejs/`, `go/` |
| Template folder | `template-<kind>` in kebab-case: `template-service` for a service, `template-package` for a library | `go/template-service/` |
| CI workflow | `<language>-<template-name>-ci.yml` | `rust-template-package-ci.yml` |
| Release workflow | `<language>-<template-name>-release.yml` | `nodejs-template-package-release.yml` |

### Forms of the project name

| Where | Form | Template | Example project |
|---|---|---|---|
| Folders, binaries, compose project, Kafka client and group ids | kebab-case | `template-service` | `payments` |
| Postgres schema, Rust library name, metric prefix | snake_case | `template_service` | `payments` |
| Service-specific environment variables | SCREAMING_SNAKE_CASE prefix | `TEMPLATE_SERVICE_PORT` | `PAYMENTS_PORT` |
| Container image | `bluchain-` + kebab-case | `bluchain-template-service`¹ | `bluchain-payments` |
| npm package | `@bluchain/` + kebab-case | `@bluchain/template-package` | `@bluchain/payments-client` |
| Go module path | repository path + folder | `…/go/template-package` | `…/go/payments-client` |
| Go package identifier | lowercase, no separators | `templatepackage` | `paymentsclient` |

¹ The Go service template's image is `bluchain-template-service-go`, so it doesn't overwrite another template's image on the same machine. A real project has one image and no suffix.

### Inside services

| Thing | Convention | Example |
|---|---|---|
| Kafka topic | `<service>.<entity>.<past-tense event>` | `template-service.item.created` |
| Dead-letter topic | `<topic>.dlq` | `template-service.item.created.dlq` |
| Service metrics | `<service_snake>_<what>_<unit or total>` | `template_service_items_created_total` |
| HTTP API paths | `/api/v<major>/<plural resource>`, JSON fields in snake_case | `/api/v1/items`, `created_at` |
| Shared environment variables | The same names in every language; never prefix them | `DATABASE_URL`, `SERVICE_API_KEY`, `KAFKA_BROKERS` |

### Release tags

| Template | Tag | Example |
|---|---|---|
| Rust and Node.js packages | `<language>-<template-name>-v<semver>` | `rust-template-package-v0.1.0` |
| Go modules | `<language>/<template-name>/v<semver>` (Go requires the folder path as the prefix) | `go/template-package/v0.1.0` |

## What every template must provide

### Shared behaviour

**Services** must be interchangeable from the outside:

- **API.** `/api/v1/*` requires `X-API-KEY` or `Authorization: Bearer`. Every response uses the `{ "success": bool, "data"?: T, "error"?: string }` envelope. Lists return `{items, total, page, per_page}` inside `data`. Database and internal errors are never shown to callers.
- **Operational endpoints.** `/health` and `/livez` (liveness, no dependency checks), `/ready` and `/readyz` (readiness: Postgres, plus Kafka when configured; 503 while shutting down), `/metrics` (Prometheus), and an OpenAPI document with Swagger UI.
- **Configuration.** A variable that means the same thing has the same name and default in every language (`DATABASE_URL`, `SERVICE_API_KEY`, `KAFKA_*`, `SHUTDOWN_*`, ...). The log level is the one exception: each language uses its usual variable (`RUST_LOG` in Rust, `LOG_LEVEL` elsewhere). The service validates its configuration at startup and lists every problem before exiting.
- **Data and events.** Postgres in the service's own schema, with migrations. Events go to Kafka when `KAFKA_BROKERS` is set and are logged otherwise. The consumer retries, then dead-letters.
- **Example feature.** The `items` API, its `item.created` event, the consumer and the background worker, so all templates can be compared directly.
- **Shutdown.** On SIGTERM: readiness fails, wait `SHUTDOWN_DRAIN_SECS`, then stop the server, the consumer and the worker.

**Packages** ship the same example helpers in every language: retry with exponential backoff and jitter, and types for the response envelope. Their public API follows semantic versioning.

### Required files

| File | Services | Packages |
|---|---|---|
| `README.md`: what you get, run, test, configure (and for packages: use it from another project, release) | Yes | Yes |
| `.gitignore` covering build output and `.env` | Yes | Yes |
| `Makefile` with the targets below | Yes | Yes, or the language's own task runner (the Node.js package uses npm scripts) |
| Lockfile committed (`Cargo.lock`, `package-lock.json`, `go.sum`) | Yes | Yes |
| `.env.example` | Yes | No |
| `Dockerfile` (non-root) and `docker-compose.yml` (service, Postgres, Redpanda) | Yes | No |
| `docs/running.md`: deploy, operate, troubleshoot | Yes | No |
| `CHANGELOG.md` | No | Yes |

### Standard `make` targets

| Target | Services | Packages |
|---|---|---|
| `help`, `test`, `lint`, `fmt` | Yes | Yes |
| `infra` (Postgres and Redpanda), `up`, `down`, `run`, `build`, `test-db`, `image` | Yes | No |

`make test` must pass without Docker or a database. Tests that need Postgres run only when `TEST_DATABASE_URL` is set, which `make test-db` does.

## CI

Each template has its own workflows in [.github/workflows/](.github/workflows/). They run only when files in that template's folder change.

| Workflow | Runs |
|---|---|
| `rust-template-service-ci.yml` | Rust service: rustfmt, clippy, tests with Postgres, image build |
| `rust-template-package-ci.yml` | Rust crate: rustfmt, clippy and tests with all features and none, docs, build on Rust 1.85 |
| `rust-template-package-release.yml` | Checks a `rust-template-package-v<version>` tag matches Cargo.toml and passes every check |
| `nodejs-template-service-ci.yml` | Node.js service: lint, tests with Postgres, image build |
| `nodejs-template-package-ci.yml` | Node.js package: lint, tests on Node 22 and 24, build, packaging checks |
| `nodejs-template-package-release.yml` | Publishes the package when a `nodejs-template-package-v<version>` tag is pushed |
| `go-template-service-ci.yml` | Go service: go vet, golangci-lint, tests with Postgres and the race detector, image build |
| `go-template-package-ci.yml` | Go module: go vet, golangci-lint, tests on Go 1.25 and 1.26 |
| `go-template-package-release.yml` | Checks a `go/template-package/v<version>` tag has a CHANGELOG entry and passes every check |
