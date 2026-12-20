use std::time::Duration;

use crate::kit::config::{self, ConfigError};
use crate::kit::db::DbConfig;
use crate::kit::kafka::KafkaConfig;
use crate::kit::{service_info, KitConfig};

/// Port used when neither `TEMPLATE_SERVICE_PORT`, `HTTP_PORT` nor `PORT` is set.
pub const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, Clone)]
pub struct AppConfig {
    /// HTTP listener, logging, metrics and shutdown settings shared by every service.
    pub kit: KitConfig,
    /// `DATABASE_URL`, `DATABASE_SCHEMA` (default `template_service`), pool sizing.
    pub db: DbConfig,
    /// `None` unless `KAFKA_BROKERS` is set; events are then only logged.
    pub kafka: Option<KafkaConfig>,
    /// `SERVICE_API_KEY`: required on every `/api/v1` request.
    pub service_api_key: String,
    /// `TEMPLATE_SERVICE_WORKER_INTERVAL_SECS` (default 30): background worker period.
    pub worker_interval: Duration,
    /// `TEMPLATE_SERVICE_CONSUME_TOPICS`: comma-separated topics for the
    /// example consumer. Empty (default) means no consumer runs.
    pub consume_topics: Vec<String>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        let kit = KitConfig::from_env(service_info!(), DEFAULT_PORT)?;
        Ok(Self {
            db: DbConfig::from_env("template_service")?,
            kafka: KafkaConfig::from_env(&kit.service)?,
            service_api_key: config::required("SERVICE_API_KEY")?,
            worker_interval: config::secs_or("TEMPLATE_SERVICE_WORKER_INTERVAL_SECS", 30)?,
            consume_topics: config::list("TEMPLATE_SERVICE_CONSUME_TOPICS"),
            kit,
        })
    }
}
