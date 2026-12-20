# Common tasks. `make help` lists them.
TAG ?= local

.PHONY: help infra down up run build test test-db lint fmt image

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-10s %s\n", $$1, $$2}'

infra: ## Start Postgres and Redpanda
	docker compose up -d --wait postgres redpanda

down: ## Stop everything (keeps volumes)
	docker compose down

up: ## Build and run the service, Postgres and Redpanda in Docker
	docker compose up --build

run: ## Run the service from source (reads .env)
	cargo run

build: ## Build the service and its tests
	cargo build --all-targets

test: ## Unit and HTTP tests (no infrastructure needed)
	cargo test

test-db: infra ## Tests including the Postgres round-trips
	TEST_DATABASE_URL=postgres://bluchain:bluchain@localhost:$${POSTGRES_PORT:-5432}/bluchain cargo test

lint: ## rustfmt check and clippy with warnings as errors
	cargo fmt --all -- --check
	cargo clippy --all-targets -- -D warnings

fmt: ## Format the code
	cargo fmt --all

image: ## Build the image bluchain-template-service:$(TAG)
	docker build -t bluchain-template-service:$(TAG) .
