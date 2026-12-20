//! The service's runtime, built into the crate.
//!
//! The service is assembled from these parts:
//!
//! | Module       | Provides |
//! |--------------|----------|
//! | [`config`]   | `.env` loading, typed env helpers, [`config::KitConfig`] (HTTP, telemetry, shutdown) |
//! | [`telemetry`]| JSON/pretty `tracing` logs and a Prometheus recorder |
//! | [`http`]     | [`http::HttpServer`]: axum server with `/health`, `/ready`, `/metrics`, request ids, tracing, HTTP metrics, API-key auth |
//! | [`error`]    | [`error::ApiError`] (HTTP errors in the standard envelope) and [`error::Error`] (startup errors) |
//! | [`response`] | [`response::ApiResponse`], [`response::PaginatedResponse`], paging helpers |
//! | [`shutdown`] | [`shutdown::Shutdown`]: SIGTERM/SIGINT handling, cancellation and task tracking |
//! | [`retry`]    | Exponential backoff for any async operation |
//! | `db`         | (feature `postgres`) pool with a per-service schema, migrations, readiness check |
//! | `kafka`      | (feature `kafka`) producer and consumer with retries and dead-letter topics |
//!
//! A service's `main` is typically:
//!
//! ```ignore
//! let kit = KitConfig::from_env(service_info!(), 8080)?;
//! let telemetry = telemetry::init(&kit)?;
//! let shutdown = Shutdown::new();
//! shutdown.listen_for_signals();
//! HttpServer::new(&kit, &telemetry).routes(my_routes).serve(shutdown.clone()).await?;
//! shutdown.wait_for_tasks(kit.shutdown.timeout).await;
//! ```

pub mod config;
pub mod error;
pub mod http;
pub mod response;
pub mod retry;
pub mod shutdown;
pub mod telemetry;

pub mod db;

pub mod kafka;

pub use config::{KitConfig, ServiceInfo};
pub use error::{ApiError, ApiResult, Error, Result};
pub use http::{HttpServer, ReadinessCheck, RouterExt};
pub use response::{ApiResponse, PaginatedResponse, Pagination};
pub use shutdown::Shutdown;
pub use telemetry::Telemetry;

/// Re-exported so services share one version of these.
pub use async_trait::async_trait;
pub use tokio_util::sync::CancellationToken;

/// [`ServiceInfo`] for the calling crate, from its `Cargo.toml` name and version.
#[macro_export]
macro_rules! service_info {
    () => {
        $crate::kit::config::ServiceInfo {
            name: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
        }
    };
}

/// The usual imports for a service crate.
pub mod prelude {
    pub use crate::kit::config::{self, KitConfig, ServiceInfo};
    pub use crate::kit::error::{ApiError, ApiResult};
    pub use crate::kit::http::{HttpServer, ReadinessCheck, RouterExt};
    pub use crate::kit::response::{ApiResponse, PaginatedResponse, Pagination};
    pub use crate::kit::shutdown::Shutdown;
    pub use crate::kit::telemetry::{self, Telemetry};
    pub use crate::kit::CancellationToken;
    pub use crate::service_info;
}

/// The macro by path, as `kit::service_info!`.
pub use crate::service_info;
