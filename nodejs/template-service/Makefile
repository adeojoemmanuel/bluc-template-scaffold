# Common tasks. `make help` lists them.
TAG ?= local

.PHONY: help install infra down up run migrate build test test-db lint fmt image

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-10s %s\n", $$1, $$2}'

install: ## Install dependencies and generate the Prisma client
	npm ci

infra: ## Start Postgres and Redpanda
	docker compose up -d --wait postgres redpanda

down: ## Stop everything (keeps volumes)
	docker compose down

up: ## Build and run the service, Postgres and Redpanda in Docker
	docker compose up --build

migrate: ## Apply migrations to DATABASE_URL (reads .env)
	npm run migrate:deploy

run: migrate ## Migrate, then run the service with reload (reads .env)
	npm run start:dev

build: ## Compile to dist/
	npm run build

test: ## Unit and HTTP tests (no infrastructure needed)
	npm test

test-db: infra ## Tests including the Postgres round-trips
	TEST_DATABASE_URL=postgres://bluchain:bluchain@localhost:$${POSTGRES_PORT:-5432}/bluchain npm test

lint: ## Type-check, ESLint and Prettier
	npm run lint

fmt: ## Format the code
	npm run format

image: ## Build the image bluchain-template-service:$(TAG)
	docker build -t bluchain-template-service:$(TAG) .
