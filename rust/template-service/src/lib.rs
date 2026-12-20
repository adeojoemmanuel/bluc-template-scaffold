//! template-service: a standalone Bluchain Rust service.
//!
//! It shows every piece a new service needs, wired the standard way:
//! config from the environment, Postgres in its own schema with embedded
//! migrations, an authenticated REST API with OpenAPI docs, events to Kafka,
//! a Kafka consumer, a periodic background worker, custom metrics, and
//! graceful shutdown. Replace the `items` example with the real domain.

pub mod config;
pub mod consumer;
pub mod db;
pub mod events;
pub mod kit;
pub mod openapi;
pub mod routes;
pub mod worker;

use std::sync::Arc;

use crate::kit::db::PostgresCheck;
use crate::kit::{HttpServer, Telemetry};
use sqlx::migrate::Migrator;
use sqlx::PgPool;

use crate::config::AppConfig;
use crate::events::EventPublisher;

/// Migrations in `./migrations`, embedded in the binary at compile time.
pub static MIGRATOR: Migrator = sqlx::migrate!();

/// Shared state handed to every handler and worker.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub events: Arc<dyn EventPublisher>,
}

/// The HTTP server with this service's routes and readiness checks. `main`
/// adds the Kafka check when Kafka is configured.
pub fn http_server(config: &AppConfig, telemetry: &Telemetry, state: AppState) -> HttpServer {
    HttpServer::new(&config.kit, telemetry)
        .readiness_check(PostgresCheck::new(state.pool.clone()))
        .routes(routes::router(state, &config.service_api_key))
}
