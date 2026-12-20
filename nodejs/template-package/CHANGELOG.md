# Changelog

All notable changes to this package. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-20

### Added

- `retry` and `backoffDelay`: exponential backoff with jitter, `shouldRetry`, `onRetry` and `AbortSignal` support.
- `ApiResponse` types and the `ok`, `fail`, `isApiResponse` and `unwrap` helpers for the shared `{success, data, error}` envelope.
