use std::time::Instant;

use async_trait::async_trait;
use rdkafka::consumer::{CommitMode, Consumer, StreamConsumer};
use rdkafka::message::{BorrowedMessage, Headers};
use rdkafka::Message;
use serde::de::DeserializeOwned;
use tokio_util::sync::CancellationToken;

use super::{KafkaConfig, KafkaProducer};
use crate::kit::error::Error;
use crate::kit::retry::RetryPolicy;

/// An owned copy of a received message, handed to [`MessageHandler`].
#[derive(Debug, Clone)]
pub struct KafkaMessage {
    pub topic: String,
    pub partition: i32,
    pub offset: i64,
    pub key: Option<Vec<u8>>,
    pub payload: Option<Vec<u8>>,
    pub headers: Vec<(String, Vec<u8>)>,
}

impl KafkaMessage {
    fn from_borrowed(m: &BorrowedMessage<'_>) -> Self {
        let headers = m
            .headers()
            .map(|hs| {
                hs.iter()
                    .map(|h| (h.key.to_string(), h.value.unwrap_or_default().to_vec()))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            topic: m.topic().to_string(),
            partition: m.partition(),
            offset: m.offset(),
            key: m.key().map(<[u8]>::to_vec),
            payload: m.payload().map(<[u8]>::to_vec),
            headers,
        }
    }

    pub fn key_str(&self) -> Option<&str> {
        self.key
            .as_deref()
            .and_then(|k| std::str::from_utf8(k).ok())
    }

    pub fn header(&self, name: &str) -> Option<&[u8]> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_slice())
    }

    /// Deserializes the payload as JSON. A bad payload is a permanent error:
    /// retrying won't fix it, so it goes to the dead-letter topic.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T, HandlerError> {
        let payload = self
            .payload
            .as_deref()
            .ok_or_else(|| HandlerError::Permanent("message has no payload".into()))?;
        serde_json::from_slice(payload)
            .map_err(|e| HandlerError::Permanent(format!("invalid JSON payload: {e}")))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum HandlerError {
    /// Might succeed later (dependency down, timeout): retried with backoff,
    /// then dead-lettered.
    #[error("{0}")]
    Retryable(String),
    /// Will never succeed (bad payload, rejected by business rules):
    /// dead-lettered at once.
    #[error("{0}")]
    Permanent(String),
}

#[async_trait]
pub trait MessageHandler: Send + Sync + 'static {
    async fn handle(&self, message: &KafkaMessage) -> Result<(), HandlerError>;
}

pub struct KafkaConsumer {
    inner: StreamConsumer,
    dlq: KafkaProducer,
    dlq_suffix: String,
    retry: RetryPolicy,
}

impl KafkaConsumer {
    /// Joins `cfg.group_id` and subscribes to `topics`.
    pub fn new(cfg: &KafkaConfig, topics: &[&str]) -> Result<Self, Error> {
        let inner: StreamConsumer = cfg
            .client_config()
            .set("group.id", &cfg.group_id)
            .set("auto.offset.reset", &cfg.auto_offset_reset)
            // Commit in the background, but only offsets we stored after
            // handling a message: at-least-once delivery.
            .set("enable.auto.commit", "true")
            .set("enable.auto.offset.store", "false")
            .set("enable.partition.eof", "false")
            .create()?;
        inner.subscribe(topics)?;
        tracing::info!(group = %cfg.group_id, ?topics, "kafka consumer subscribed");
        Ok(Self {
            inner,
            dlq: KafkaProducer::new(cfg)?,
            dlq_suffix: cfg.dlq_suffix.clone(),
            retry: cfg.retry.clone(),
        })
    }

    /// Consumes until `shutdown` is cancelled. The message in progress is
    /// finished first; then stored offsets are committed synchronously.
    pub async fn run<H: MessageHandler>(self, handler: H, shutdown: CancellationToken) {
        loop {
            let received = tokio::select! {
                _ = shutdown.cancelled() => break,
                r = self.inner.recv() => r,
            };
            let borrowed = match received {
                Ok(m) => m,
                Err(e) => {
                    // Transient (broker restart, topic not created yet); retried.
                    tracing::warn!(error = %e, "kafka receive failed");
                    tokio::time::sleep(self.retry.initial_backoff).await;
                    continue;
                }
            };
            let message = KafkaMessage::from_borrowed(&borrowed);
            if self.process(&handler, &message, &shutdown).await {
                if let Err(e) = self.inner.store_offset_from_message(&borrowed) {
                    tracing::error!(error = %e, topic = %message.topic, offset = message.offset, "storing offset failed");
                }
            }
        }

        if let Err(e) = self.inner.commit_consumer_state(CommitMode::Sync) {
            // NoOffset just means nothing new was consumed.
            tracing::debug!(error = %e, "final offset commit");
        }
        self.dlq.flush(std::time::Duration::from_secs(5));
        tracing::info!("kafka consumer stopped");
    }

    /// Handles one message with retries and dead-lettering. Returns true when
    /// the offset may be stored (handled, or safely in the DLQ).
    async fn process<H: MessageHandler>(
        &self,
        handler: &H,
        message: &KafkaMessage,
        shutdown: &CancellationToken,
    ) -> bool {
        let topic = message.topic.clone();
        let started = Instant::now();
        let mut attempt = 1;
        let failure = loop {
            match handler.handle(message).await {
                Ok(()) => {
                    record(&topic, "ok", started);
                    return true;
                }
                Err(HandlerError::Permanent(e)) => break e,
                Err(HandlerError::Retryable(e)) if attempt < self.retry.max_attempts => {
                    let delay = self.retry.backoff(attempt);
                    tracing::warn!(%topic, offset = message.offset, attempt, ?delay, error = %e, "handler failed, retrying");
                    tokio::select! {
                        _ = tokio::time::sleep(delay) => {}
                        // Leave the offset unstored: redelivered after restart.
                        _ = shutdown.cancelled() => return false,
                    }
                    attempt += 1;
                }
                Err(HandlerError::Retryable(e)) => break e,
            }
        };

        record(&topic, "dlq", started);
        self.dead_letter(message, &failure, shutdown).await
    }

    /// Publishes to the DLQ, retrying until it works or shutdown starts.
    async fn dead_letter(
        &self,
        message: &KafkaMessage,
        error: &str,
        shutdown: &CancellationToken,
    ) -> bool {
        let dlq_topic = format!("{}{}", message.topic, self.dlq_suffix);
        let partition = message.partition.to_string();
        let offset = message.offset.to_string();
        let headers = [
            ("x-error", error),
            ("x-original-topic", message.topic.as_str()),
            ("x-original-partition", partition.as_str()),
            ("x-original-offset", offset.as_str()),
        ];
        let key = message.key_str().unwrap_or("");
        let payload = message.payload.as_deref().unwrap_or_default();
        tracing::error!(topic = %message.topic, offset = message.offset, %dlq_topic, %error, "sending message to dead-letter topic");

        let mut attempt = 1;
        loop {
            match self.dlq.send(&dlq_topic, key, payload, &headers).await {
                Ok(()) => return true,
                Err(e) => {
                    tracing::error!(%dlq_topic, error = %e, "dead-letter publish failed; retrying");
                    tokio::select! {
                        _ = tokio::time::sleep(self.retry.backoff(attempt)) => {}
                        _ = shutdown.cancelled() => return false,
                    }
                    attempt += 1;
                }
            }
        }
    }
}

fn record(topic: &str, result: &'static str, started: Instant) {
    metrics::counter!("kafka_messages_consumed_total", "topic" => topic.to_string(), "result" => result)
        .increment(1);
    metrics::histogram!("kafka_handler_duration_seconds", "topic" => topic.to_string())
        .record(started.elapsed().as_secs_f64());
}
