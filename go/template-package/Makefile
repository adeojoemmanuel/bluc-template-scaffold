# Common tasks. `make help` lists them.
GOLANGCI_LINT ?= go run github.com/golangci/golangci-lint/v2/cmd/golangci-lint@v2.16.0

.PHONY: help test lint fmt doc cover

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-8s %s\n", $$1, $$2}'

test: ## Tests and examples, with the race detector
	go test -race ./...

lint: ## go vet and golangci-lint
	go vet ./...
	$(GOLANGCI_LINT) run ./...

fmt: ## Format the code
	$(GOLANGCI_LINT) fmt ./...

doc: ## Show the package documentation
	go doc -all .

cover: ## Test coverage report in the browser
	go test -coverprofile=coverage.out ./... && go tool cover -html=coverage.out
