# Common tasks. `make help` lists them.
TAG ?= local
GOLANGCI_LINT ?= go run github.com/golangci/golangci-lint/v2/cmd/golangci-lint@v2.16.0
GOOSE ?= go run github.com/pressly/goose/v3/cmd/goose@v3.30.2

.PHONY: help infra down up run build test test-db lint fmt image migration

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-10s %s\n", $$1, $$2}'

infra: ## Start Postgres and Redpanda
	docker compose up -d --wait postgres redpanda

down: ## Stop everything (keeps volumes)
	docker compose down

up: ## Build and run the service, Postgres and Redpanda in Docker
	docker compose up --build

run: ## Run the service from source (reads .env; migrates on start)
	go run ./cmd/template-service

build: ## Build the binary into bin/
	CGO_ENABLED=0 go build -trimpath -o bin/template-service ./cmd/template-service

test: ## Unit and HTTP tests (no infrastructure needed)
	go test -race ./...

test-db: infra ## Tests including the Postgres round-trips
	TEST_DATABASE_URL=postgres://bluchain:bluchain@localhost:$${POSTGRES_PORT:-5432}/bluchain go test -race -count=1 ./...

lint: ## go vet and golangci-lint
	go vet ./...
	$(GOLANGCI_LINT) run ./...

fmt: ## Format the code
	$(GOLANGCI_LINT) fmt ./...

image: ## Build the image bluchain-template-service-go:$(TAG)
	docker build -t bluchain-template-service-go:$(TAG) .

migration: ## Add a migration: make migration name=add_something
	@test -n "$(name)" || (echo "usage: make migration name=add_something" && exit 1)
	$(GOOSE) -s -dir migrations create $(name) sql
