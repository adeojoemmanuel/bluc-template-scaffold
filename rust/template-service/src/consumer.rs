//! Example Kafka consumer. Runs only when `KAFKA_BROKERS` and
//! `TEMPLATE_SERVICE_CONSUME_TOPICS` are both set.
//!
//! Return `HandlerError::Retryable` for failures that may pass on retry
//! (database down) and `HandlerError::Permanent` for ones that never will
//! (bad payload). src/kit retries, then dead-letters to `<topic>.dlq`.
//! Delivery is at-least-once, so handling must be idempotent.

use crate::kit::kafka::{HandlerError, KafkaMessage, MessageHandler};
use async_trait::async_trait;
use serde::Deserialize;
use uuid::Uuid;

use crate::AppState;

#[derive(Debug, Deserialize)]
struct ItemEvent {
    id: Uuid,
    name: String,
}

pub struct ExampleHandler {
    state: AppState,
}

impl ExampleHandler {
    pub fn new(state: AppState) -> Self {
        Self { state }
    }
}

#[async_trait]
impl MessageHandler for ExampleHandler {
    async fn handle(&self, message: &KafkaMessage) -> Result<(), HandlerError> {
        let event: ItemEvent = message.json()?;
        // Idempotent read: replaying the message changes nothing.
        let exists = crate::db::items::get(&self.state.pool, event.id)
            .await
            .map_err(|e| HandlerError::Retryable(e.to_string()))?
            .is_some();
        tracing::info!(
            topic = %message.topic,
            item_id = %event.id,
            name = %event.name,
            exists,
            "received item event"
        );
        Ok(())
    }
}
