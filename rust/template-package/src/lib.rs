//! Shared helpers for Bluchain Rust services.
//!
//! - [`ApiResponse`] and [`Paginated`]: the `{success, data, error}` envelope
//!   every service returns, for building responses and parsing other
//!   services' responses.
//! - [`retry`] and [`retry_if`]: exponential backoff with jitter for async
//!   operations (feature `retry`, on by default; needs Tokio).
//!
//! Everything exported here is the public API and covered by semver:
//! removing or changing an export is a breaking change.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod envelope;
#[cfg(feature = "retry")]
mod retry;

pub use envelope::{ApiResponse, EnvelopeError, Paginated};
#[cfg(feature = "retry")]
pub use retry::{RetryPolicy, retry, retry_if};
