//! PostgreSQL: connection pool, per-service schema, migrations, readiness.
//!
//! Every service owns one schema (`DATABASE_SCHEMA`, default chosen by the
//! service). Services can share a Postgres cluster or database without
//! sharing tables: the schema is created if missing and every pooled
//! connection runs with `search_path = <schema>, public`, so unqualified
//! table names, including sqlx's `_sqlx_migrations`, live in the service's
//! own schema.
//!
//! Migrations are embedded at compile time with `sqlx::migrate!()` and run on
//! startup. sqlx takes a Postgres advisory lock while migrating, so several
//! replicas starting at once is safe.

use std::time::Duration;

use async_trait::async_trait;
use sqlx::migrate::Migrator;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{Connection, Executor, PgPool};

use crate::kit::config::{self, ConfigError};
use crate::kit::error::Error;
use crate::kit::http::ReadinessCheck;

pub use sqlx::PgPool as Pool;

#[derive(Debug, Clone)]
pub struct DbConfig {
    /// `DATABASE_URL` (required).
    pub url: String,
    /// `DATABASE_SCHEMA`: the schema this service owns.
    pub schema: String,
    /// `DATABASE_MAX_CONNECTIONS` (default 10).
    pub max_connections: u32,
    /// `DATABASE_MIN_CONNECTIONS` (default 0).
    pub min_connections: u32,
    /// `DATABASE_ACQUIRE_TIMEOUT_SECS` (default 5).
    pub acquire_timeout: Duration,
    /// `DATABASE_RUN_MIGRATIONS` (default true). Turn off if migrations run
    /// as a separate job.
    pub run_migrations: bool,
}

impl DbConfig {
    /// `default_schema` applies when `DATABASE_SCHEMA` is unset. New services
    /// use their own name (`payments_service`); services migrated from a
    /// dedicated database pass `"public"` so existing data stays where it is.
    pub fn from_env(default_schema: &str) -> Result<Self, ConfigError> {
        let schema = config::var_or("DATABASE_SCHEMA", default_schema);
        validate_schema(&schema)
            .map_err(|reason| ConfigError::invalid("DATABASE_SCHEMA", schema.clone(), reason))?;
        Ok(Self {
            url: config::required("DATABASE_URL")?,
            schema,
            max_connections: config::parse_or("DATABASE_MAX_CONNECTIONS", 10)?,
            min_connections: config::parse_or("DATABASE_MIN_CONNECTIONS", 0)?,
            acquire_timeout: config::secs_or("DATABASE_ACQUIRE_TIMEOUT_SECS", 5)?,
            run_migrations: config::bool_or("DATABASE_RUN_MIGRATIONS", true)?,
        })
    }

    /// The URL with any password replaced, safe to log.
    pub fn redacted_url(&self) -> String {
        match self.url.parse::<PgConnectOptions>() {
            Ok(opts) => format!(
                "postgres://{}@{}:{}/{}",
                opts.get_username(),
                opts.get_host(),
                opts.get_port(),
                opts.get_database().unwrap_or("")
            ),
            Err(_) => "<unparseable DATABASE_URL>".to_string(),
        }
    }

    fn pool_options(&self) -> PgPoolOptions {
        let search_path = format!("SET search_path TO \"{}\", public", self.schema);
        PgPoolOptions::new()
            .max_connections(self.max_connections)
            .min_connections(self.min_connections)
            .acquire_timeout(self.acquire_timeout)
            .after_connect(move |conn, _meta| {
                let sql = search_path.clone();
                Box::pin(async move {
                    conn.execute(sql.as_str()).await?;
                    Ok(())
                })
            })
    }

    fn connect_options(&self) -> Result<PgConnectOptions, sqlx::Error> {
        self.url.parse::<PgConnectOptions>()
    }
}

/// Schema names are interpolated into SQL, so only plain identifiers pass.
fn validate_schema(schema: &str) -> Result<(), &'static str> {
    let mut chars = schema.chars();
    let first_ok = matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c == '_');
    let rest_ok = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if first_ok && rest_ok && schema.len() <= 63 {
        Ok(())
    } else {
        Err("use lowercase letters, digits and underscores, starting with a letter or underscore")
    }
}

/// Creates the schema if needed and opens the pool.
pub async fn connect(cfg: &DbConfig) -> Result<PgPool, Error> {
    let options = cfg.connect_options()?;
    if cfg.schema != "public" {
        let mut conn = sqlx::PgConnection::connect_with(&options).await?;
        conn.execute(format!("CREATE SCHEMA IF NOT EXISTS \"{}\"", cfg.schema).as_str())
            .await?;
        conn.close().await?;
    }
    let pool = cfg.pool_options().connect_with(options).await?;
    tracing::info!(database = %cfg.redacted_url(), schema = %cfg.schema, "connected to PostgreSQL");
    Ok(pool)
}

/// A pool that connects on first use. Startup doesn't need the database;
/// handy for tests of routes that don't touch it.
pub fn connect_lazy(cfg: &DbConfig) -> Result<PgPool, Error> {
    Ok(cfg.pool_options().connect_lazy_with(cfg.connect_options()?))
}

/// Applies `migrator` (from `sqlx::migrate!()`) to the service's schema.
pub async fn migrate(pool: &PgPool, migrator: &Migrator) -> Result<(), Error> {
    migrator.run(pool).await?;
    tracing::info!(
        migrations = migrator.iter().count(),
        "database migrations applied"
    );
    Ok(())
}

/// [`connect`], then [`migrate`] unless `DATABASE_RUN_MIGRATIONS=false`.
pub async fn connect_and_migrate(cfg: &DbConfig, migrator: &Migrator) -> Result<PgPool, Error> {
    let pool = connect(cfg).await?;
    if cfg.run_migrations {
        migrate(&pool, migrator).await?;
    } else {
        tracing::info!("DATABASE_RUN_MIGRATIONS=false: skipping migrations");
    }
    Ok(pool)
}

/// Readiness check: `SELECT 1` on the pool.
#[derive(Clone)]
pub struct PostgresCheck {
    pool: PgPool,
}

impl PostgresCheck {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl ReadinessCheck for PostgresCheck {
    fn name(&self) -> &str {
        "postgres"
    }

    async fn check(&self) -> Result<(), String> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_names_are_validated() {
        assert!(validate_schema("payments_service").is_ok());
        assert!(validate_schema("public").is_ok());
        assert!(validate_schema("_x1").is_ok());
        assert!(validate_schema("Payments").is_err());
        assert!(validate_schema("1abc").is_err());
        assert!(validate_schema("a\"; DROP TABLE x; --").is_err());
        assert!(validate_schema("").is_err());
    }
}
