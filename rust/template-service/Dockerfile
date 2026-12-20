# syntax=docker/dockerfile:1.7
#
#   docker build -t bluchain-template-service .
#
# Dependencies are cooked in their own layer (cargo-chef) so a source change
# rebuilds only this crate. Migrations are embedded in the binary.

ARG RUST_IMAGE=rust:1-bookworm
ARG RUNTIME_IMAGE=debian:bookworm-slim

FROM ${RUST_IMAGE} AS chef
RUN cargo install cargo-chef --locked --version ^0.1
WORKDIR /app

FROM chef AS planner
COPY . .
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS builder
# cmake/zlib for librdkafka; the rest is already in the rust image.
RUN apt-get update \
 && apt-get install -y --no-install-recommends cmake zlib1g-dev \
 && rm -rf /var/lib/apt/lists/*
COPY --from=planner /app/recipe.json recipe.json
# Cargo features for the build, e.g. CARGO_FEATURES=kafka-tls for managed Kafka.
ARG CARGO_FEATURES=""
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cargo chef cook --release ${CARGO_FEATURES:+--features "$CARGO_FEATURES"} --recipe-path recipe.json
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    cargo build --release --locked ${CARGO_FEATURES:+--features "$CARGO_FEATURES"} --bin template-service \
 && cp target/release/template-service /usr/local/bin/service

FROM ${RUNTIME_IMAGE} AS runtime
# Extra apt packages for the runtime image, space-separated, e.g. RUNTIME_PACKAGES="curl".
ARG RUNTIME_PACKAGES=""
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates ${RUNTIME_PACKAGES} \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 app \
 && useradd --system --uid 10001 --gid app --home-dir /app app \
 && mkdir -p /app/data && chown -R app:app /app
WORKDIR /app
COPY --from=builder /usr/local/bin/service /usr/local/bin/service
USER 10001:10001

# The service listens on 8080 in a container, logs JSON and drains briefly
# on SIGTERM. Override per deployment as needed.
ENV HTTP_HOST=0.0.0.0 \
    HTTP_PORT=8080 \
    LOG_FORMAT=json \
    SHUTDOWN_DRAIN_SECS=5
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/service"]
