//! Kafka (Redpanda in our clusters) over rdkafka.
//!
//! - [`KafkaProducer`]: JSON or raw publishing with idempotence on and
//!   app-level retries for transient errors.
//! - [`KafkaConsumer`]: at-least-once consumption. Offsets are stored only
//!   after a message is handled (or dead-lettered), so a crash re-delivers
//!   rather than loses. Retryable failures are retried with backoff; messages
//!   that still fail, or fail permanently, go to `<topic><dlq_suffix>`
//!   (default `<topic>.dlq`) with the error in headers.
//! - [`KafkaCheck`]: readiness check that fetches cluster metadata.
//!
//! Handlers must be idempotent: at-least-once means a message can arrive
//! twice after a rebalance or restart.

mod consumer;
mod producer;

pub use consumer::{HandlerError, KafkaConsumer, KafkaMessage, MessageHandler};
pub use producer::{KafkaCheck, KafkaProducer};

use std::time::Duration;

use rdkafka::ClientConfig;

use crate::kit::config::{self, ConfigError, ServiceInfo};
use crate::kit::retry::RetryPolicy;

#[derive(Debug, Clone)]
pub struct KafkaConfig {
    /// `KAFKA_BROKERS`: comma-separated `host:port` list.
    pub brokers: String,
    /// `KAFKA_CLIENT_ID` (default: service name).
    pub client_id: String,
    /// `KAFKA_GROUP_ID` (default: service name). Consumers only.
    pub group_id: String,
    /// `KAFKA_SECURITY_PROTOCOL`: plaintext (default), ssl, sasl_plaintext, sasl_ssl.
    /// TLS needs the `kafka-tls` feature.
    pub security_protocol: Option<String>,
    /// `KAFKA_SASL_MECHANISM`: PLAIN, SCRAM-SHA-256, SCRAM-SHA-512.
    pub sasl_mechanism: Option<String>,
    /// `KAFKA_SASL_USERNAME` / `KAFKA_SASL_PASSWORD`.
    pub sasl_username: Option<String>,
    pub sasl_password: Option<String>,
    /// `KAFKA_SSL_CA_LOCATION`: CA bundle path for TLS.
    pub ssl_ca_location: Option<String>,
    /// `KAFKA_MESSAGE_TIMEOUT_MS` (default 30000): how long librdkafka keeps
    /// retrying one delivery internally.
    pub message_timeout: Duration,
    /// `KAFKA_MAX_RETRIES` (default 5) and `KAFKA_RETRY_BACKOFF_MS` (default 200):
    /// app-level retries for sends and for handler failures.
    pub retry: RetryPolicy,
    /// `KAFKA_DLQ_SUFFIX` (default `.dlq`).
    pub dlq_suffix: String,
    /// `KAFKA_AUTO_OFFSET_RESET` (default `earliest`).
    pub auto_offset_reset: String,
}

impl KafkaConfig {
    /// `None` when `KAFKA_BROKERS` is unset, so Kafka stays optional for
    /// local runs.
    pub fn from_env(service: &ServiceInfo) -> Result<Option<Self>, ConfigError> {
        let Some(brokers) = config::var("KAFKA_BROKERS") else {
            return Ok(None);
        };
        Ok(Some(Self {
            brokers,
            client_id: config::var_or("KAFKA_CLIENT_ID", service.name),
            group_id: config::var_or("KAFKA_GROUP_ID", service.name),
            security_protocol: config::var("KAFKA_SECURITY_PROTOCOL"),
            sasl_mechanism: config::var("KAFKA_SASL_MECHANISM"),
            sasl_username: config::var("KAFKA_SASL_USERNAME"),
            sasl_password: config::var("KAFKA_SASL_PASSWORD"),
            ssl_ca_location: config::var("KAFKA_SSL_CA_LOCATION"),
            message_timeout: config::millis_or("KAFKA_MESSAGE_TIMEOUT_MS", 30_000)?,
            retry: RetryPolicy::new(
                config::parse_or("KAFKA_MAX_RETRIES", 5)?,
                config::millis_or("KAFKA_RETRY_BACKOFF_MS", 200)?,
            ),
            dlq_suffix: config::var_or("KAFKA_DLQ_SUFFIX", ".dlq"),
            auto_offset_reset: config::var_or("KAFKA_AUTO_OFFSET_RESET", "earliest"),
        }))
    }

    /// Settings shared by producers and consumers.
    pub fn client_config(&self) -> ClientConfig {
        let mut cfg = ClientConfig::new();
        cfg.set("bootstrap.servers", &self.brokers)
            .set("client.id", &self.client_id);
        if let Some(v) = &self.security_protocol {
            cfg.set("security.protocol", v);
        }
        if let Some(v) = &self.sasl_mechanism {
            cfg.set("sasl.mechanism", v);
        }
        if let Some(v) = &self.sasl_username {
            cfg.set("sasl.username", v);
        }
        if let Some(v) = &self.sasl_password {
            cfg.set("sasl.password", v);
        }
        if let Some(v) = &self.ssl_ca_location {
            cfg.set("ssl.ca.location", v);
        }
        cfg
    }
}
