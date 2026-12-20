# Changelog

All notable changes to this module. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-20

### Added

- `Response`, `Paginated`, `OK`, `Fail`, `ServiceError` and `ErrMissingData` for the shared `{success, data, error}` envelope, with `Response.Unwrap`.
- `Do`, `Retry`, `Policy`, `DefaultPolicy` and `Permanent`: exponential backoff with jitter and context cancellation.
