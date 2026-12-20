//! Outbound events.
//!
//! Handlers depend on the [`EventPublisher`] trait, not on Kafka, so they
//! can be tested without a broker and the service runs locally without one.

use crate::kit::kafka::KafkaProducer;
use async_trait::async_trait;
use serde_json::Value;

/// Topics this service publishes. Prefix them with the service name so
/// ownership is obvious on a shared cluster.
pub mod topics {
    pub const ITEM_CREATED: &str = "template-service.item.created";
}

#[async_trait]
pub trait EventPublisher: Send + Sync {
    async fn publish(&self, topic: &str, key: &str, payload: &Value) -> Result<(), String>;
}

/// Publishes JSON to Kafka (with retries, see `KafkaProducer::send`).
pub struct KafkaPublisher {
    producer: KafkaProducer,
}

impl KafkaPublisher {
    pub fn new(producer: KafkaProducer) -> Self {
        Self { producer }
    }
}

#[async_trait]
impl EventPublisher for KafkaPublisher {
    async fn publish(&self, topic: &str, key: &str, payload: &Value) -> Result<(), String> {
        self.producer
            .send_json(topic, key, payload)
            .await
            .map_err(|e| e.to_string())
    }
}

/// Logs each event instead of publishing it. Used when `KAFKA_BROKERS` is unset.
pub struct LogPublisher;

#[async_trait]
impl EventPublisher for LogPublisher {
    async fn publish(&self, topic: &str, key: &str, payload: &Value) -> Result<(), String> {
        tracing::info!(topic, key, %payload, "event (log-only publisher)");
        Ok(())
    }
}
