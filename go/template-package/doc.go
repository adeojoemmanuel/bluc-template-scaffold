// Package templatepackage holds shared helpers for Bluchain Go services.
//
//   - [Response] and [Paginated]: the {success, data, error} envelope every
//     service returns, for building responses and parsing other services'
//     responses.
//   - [Do] and [Retry]: exponential backoff with jitter for operations that
//     may fail for a while, with [Permanent] to stop early.
//
// Everything exported here is the public API and follows semantic
// versioning: removing or changing an export is a breaking change.
package templatepackage
