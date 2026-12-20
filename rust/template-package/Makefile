# Common tasks. `make help` lists them.

.PHONY: help build test lint fmt doc check

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  %-8s %s\n", $$1, $$2}'

build: ## Build the library, tests and examples
	cargo build --all-targets

test: ## Tests with default features, then without them
	cargo test
	cargo test --lib --no-default-features

lint: ## rustfmt check and clippy (all features and none) with warnings as errors
	cargo fmt --all -- --check
	cargo clippy --all-targets --all-features -- -D warnings
	cargo clippy --lib --no-default-features -- -D warnings

fmt: ## Format the code
	cargo fmt --all

doc: ## Build the docs and open them
	cargo doc --no-deps --all-features --open

check: lint test ## Everything CI runs, except the MSRV build
	RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features
