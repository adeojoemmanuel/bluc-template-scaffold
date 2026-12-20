# Changelog

All notable changes to this crate. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-20

### Added

- `ApiResponse`, `Paginated` and `EnvelopeError` for the shared `{success, data, error}` envelope, with `ApiResponse::into_result`.
- `retry`, `retry_if` and `RetryPolicy` (feature `retry`, on by default): exponential backoff with jitter on Tokio.
