use std::time::Duration;

use async_trait::async_trait;
use rdkafka::error::{KafkaError, RDKafkaErrorCode};
use rdkafka::message::{Header, OwnedHeaders};
use rdkafka::producer::{FutureProducer, FutureRecord, Producer};
use serde::Serialize;

use super::KafkaConfig;
use crate::kit::error::Error;
use crate::kit::http::ReadinessCheck;
use crate::kit::retry::{retry_if, RetryPolicy};

#[derive(Clone)]
pub struct KafkaProducer {
    inner: FutureProducer,
    retry: RetryPolicy,
    queue_timeout: Duration,
}

impl KafkaProducer {
    pub fn new(cfg: &KafkaConfig) -> Result<Self, Error> {
        let inner: FutureProducer = cfg
            .client_config()
            // Exactly-once per partition on the broker side; safe with retries.
            .set("enable.idempotence", "true")
            .set("acks", "all")
            .set("compression.type", "lz4")
            .set(
                "message.timeout.ms",
                cfg.message_timeout.as_millis().to_string(),
            )
            .create()?;
        Ok(Self {
            inner,
            retry: cfg.retry.clone(),
            queue_timeout: Duration::from_secs(5),
        })
    }

    /// Sends one message, retrying transient failures (queue full, broker
    /// unavailable, timeouts) with backoff.
    pub async fn send(
        &self,
        topic: &str,
        key: &str,
        payload: &[u8],
        headers: &[(&str, &str)],
    ) -> Result<(), KafkaError> {
        let result = retry_if(&self.retry, "kafka send", is_retryable, |_| async {
            let mut owned = OwnedHeaders::new();
            for (k, v) in headers {
                owned = owned.insert(Header {
                    key: k,
                    value: Some(v.as_bytes()),
                });
            }
            let record = FutureRecord::to(topic)
                .key(key)
                .payload(payload)
                .headers(owned);
            self.inner
                .send(record, self.queue_timeout)
                .await
                .map(|_| ())
                .map_err(|(e, _msg)| e)
        })
        .await;

        let outcome = if result.is_ok() { "ok" } else { "error" };
        metrics::counter!(
            "kafka_messages_produced_total",
            "topic" => topic.to_string(),
            "result" => outcome
        )
        .increment(1);
        result
    }

    /// Serializes `value` as JSON and sends it.
    pub async fn send_json<T: Serialize + ?Sized>(
        &self,
        topic: &str,
        key: &str,
        value: &T,
    ) -> Result<(), Error> {
        let payload = serde_json::to_vec(value).map_err(Error::other)?;
        self.send(
            topic,
            key,
            &payload,
            &[("content-type", "application/json")],
        )
        .await?;
        Ok(())
    }

    /// Waits for queued messages to be delivered. Call during shutdown.
    pub fn flush(&self, timeout: Duration) {
        if let Err(e) = self.inner.flush(timeout) {
            tracing::warn!(error = %e, "kafka producer flush incomplete");
        }
    }

    pub fn readiness_check(&self) -> KafkaCheck {
        KafkaCheck {
            producer: self.inner.clone(),
        }
    }
}

/// Errors worth another attempt. Oversized or malformed messages and
/// authorization failures will fail the same way every time.
fn is_retryable(err: &KafkaError) -> bool {
    !matches!(
        err.rdkafka_error_code(),
        Some(
            RDKafkaErrorCode::MessageSizeTooLarge
                | RDKafkaErrorCode::InvalidMessage
                | RDKafkaErrorCode::TopicAuthorizationFailed
                | RDKafkaErrorCode::ClusterAuthorizationFailed
        )
    )
}

/// Readiness check: the brokers answer a metadata request.
#[derive(Clone)]
pub struct KafkaCheck {
    producer: FutureProducer,
}

#[async_trait]
impl ReadinessCheck for KafkaCheck {
    fn name(&self) -> &str {
        "kafka"
    }

    async fn check(&self) -> Result<(), String> {
        let producer = self.producer.clone();
        // fetch_metadata blocks the calling thread.
        tokio::task::spawn_blocking(move || {
            producer
                .client()
                .fetch_metadata(None, Duration::from_secs(2))
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }
}
