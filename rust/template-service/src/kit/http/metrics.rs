//! Per-request HTTP metrics.

use std::time::Instant;

use axum::extract::{MatchedPath, Request};
use axum::middleware::Next;
use axum::response::Response;

/// Paths scraped by probes and Prometheus; counting them only adds noise.
const UNTRACKED: &[&str] = &["/health", "/livez", "/ready", "/readyz", "/metrics"];

/// Records `http_requests_total` and `http_request_duration_seconds`,
/// labelled by method, matched route template (`/api/v1/items/{id}`, so
/// label cardinality stays bounded) and status code.
pub(crate) async fn track_http(req: Request, next: Next) -> Response {
    let path = match req.extensions().get::<MatchedPath>() {
        Some(p) => p.as_str().to_owned(),
        None => "unmatched".to_owned(),
    };
    if UNTRACKED.contains(&path.as_str()) {
        return next.run(req).await;
    }

    let method = req.method().as_str().to_owned();
    let started = Instant::now();
    let response = next.run(req).await;
    let status = response.status().as_u16().to_string();

    let labels = [("method", method), ("path", path), ("status", status)];
    metrics::counter!("http_requests_total", &labels).increment(1);
    metrics::histogram!("http_request_duration_seconds", &labels)
        .record(started.elapsed().as_secs_f64());
    response
}
