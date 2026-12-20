# syntax=docker/dockerfile:1
# Static binary on distroless: no shell, runs as non-root.
#   docker build -t bluchain-template-service-go .

ARG GO_IMAGE=golang:1.26-bookworm

FROM ${GO_IMAGE} AS build
WORKDIR /src
COPY go.mod go.sum ./
RUN --mount=type=cache,target=/go/pkg/mod go mod download
COPY . .
RUN --mount=type=cache,target=/go/pkg/mod --mount=type=cache,target=/root/.cache/go-build \
    CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/template-service ./cmd/template-service

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /out/template-service /usr/local/bin/template-service
ENV PORT=8080 \
    LOG_FORMAT=json
EXPOSE 8080
HEALTHCHECK --interval=10s --timeout=3s --start-period=10s --retries=3 \
  CMD ["/usr/local/bin/template-service", "healthcheck"]
ENTRYPOINT ["/usr/local/bin/template-service"]
