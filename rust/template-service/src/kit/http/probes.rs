//! `/health`, `/livez`, `/ready`, `/readyz` and `/metrics`.

use std::future::Future;
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Map, Value};

use super::ProbeState;

/// How long one readiness check may take before it counts as failed.
const CHECK_TIMEOUT: Duration = Duration::from_secs(3);

/// A dependency that must be reachable for the service to take traffic
/// (database, Kafka, an upstream service).
#[async_trait]
pub trait ReadinessCheck: Send + Sync {
    /// Short name shown in the `/ready` response and the `check` metric label.
    fn name(&self) -> &str;

    async fn check(&self) -> Result<(), String>;
}

/// A [`ReadinessCheck`] from a closure:
/// `check_fn("upstream", move || { let c = client.clone(); async move { c.ping().await.map_err(|e| e.to_string()) } })`.
pub fn check_fn<F, Fut>(name: impl Into<String>, f: F) -> impl ReadinessCheck
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), String>> + Send + 'static,
{
    FnCheck {
        name: name.into(),
        f,
    }
}

struct FnCheck<F> {
    name: String,
    f: F,
}

#[async_trait]
impl<F, Fut> ReadinessCheck for FnCheck<F>
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), String>> + Send + 'static,
{
    fn name(&self) -> &str {
        &self.name
    }

    async fn check(&self) -> Result<(), String> {
        (self.f)().await
    }
}

/// Liveness: answers as long as the process can serve HTTP. Never checks
/// dependencies, so a database outage doesn't get pods restarted.
pub(crate) async fn liveness(State(state): State<Arc<ProbeState>>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "service": state.service.name,
        "version": state.service.version,
        "uptime_seconds": state.started.elapsed().as_secs(),
    }))
}

/// Readiness: 200 when every check passes, 503 otherwise or once shutdown
/// has started.
pub(crate) async fn readiness(State(state): State<Arc<ProbeState>>) -> (StatusCode, Json<Value>) {
    if state.shutdown.is_triggered() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "shutting_down", "service": state.service.name })),
        );
    }

    let results = futures::future::join_all(state.checks.iter().map(|c| async move {
        let started = Instant::now();
        let outcome = match tokio::time::timeout(CHECK_TIMEOUT, c.check()).await {
            Ok(r) => r,
            Err(_) => Err(format!("timed out after {}s", CHECK_TIMEOUT.as_secs())),
        };
        (c.name().to_string(), outcome, started.elapsed())
    }))
    .await;

    let mut ready = true;
    let mut checks = Map::new();
    for (name, outcome, elapsed) in results {
        let latency_ms = elapsed.as_millis() as u64;
        let up = outcome.is_ok();
        metrics::gauge!("readiness_check_up", "check" => name.clone()).set(if up {
            1.0
        } else {
            0.0
        });
        let entry = match outcome {
            Ok(()) => json!({ "status": "up", "latency_ms": latency_ms }),
            Err(error) => {
                ready = false;
                tracing::warn!(check = %name, %error, "readiness check failed");
                json!({ "status": "down", "latency_ms": latency_ms, "error": error })
            }
        };
        checks.insert(name, entry);
    }

    let status = if ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(json!({
            "status": if ready { "ready" } else { "not_ready" },
            "service": state.service.name,
            "checks": checks,
        })),
    )
}

pub(crate) async fn metrics(State(state): State<Arc<ProbeState>>) -> Response {
    match state.telemetry.render_metrics() {
        Some(body) => (
            [(
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            )],
            body,
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, "metrics disabled").into_response(),
    }
}
