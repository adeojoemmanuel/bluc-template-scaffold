//! HTTP behaviour that needs no database: probes, metrics, auth, docs.
//! The pool points at a closed port, so anything touching Postgres fails fast.

mod common;

use axum::http::StatusCode;
use common::*;
use template_service::kit::{db, telemetry, Shutdown};

fn setup() -> (axum::Router, Shutdown) {
    let cfg = config(
        "postgres://nobody:nothing@127.0.0.1:1/none",
        "template_service",
    );
    let pool = db::connect_lazy(&cfg.db).unwrap();
    let telemetry = telemetry::init(&cfg.kit).unwrap();
    let shutdown = Shutdown::new();
    (app(&cfg, pool, &telemetry, &shutdown), shutdown)
}

#[tokio::test]
async fn liveness_is_independent_of_the_database() {
    let (app, _) = setup();
    for path in ["/health", "/livez"] {
        let (status, body) = call(&app, get(path)).await;
        assert_eq!(status, StatusCode::OK, "{path}");
        assert_eq!(body["status"], "ok");
        assert_eq!(body["service"], "template-service");
    }
}

#[tokio::test]
async fn readiness_fails_without_the_database() {
    let (app, _) = setup();
    let (status, body) = call(&app, get("/ready")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["checks"]["postgres"]["status"], "down");
}

#[tokio::test]
async fn readiness_reports_shutting_down() {
    let (app, shutdown) = setup();
    shutdown.trigger();
    let (status, body) = call(&app, get("/readyz")).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["status"], "shutting_down");
}

#[tokio::test]
async fn api_requires_the_api_key() {
    let (app, _) = setup();
    let (status, body) = call(&app, get("/api/v1/items")).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["success"], false);
}

#[tokio::test]
async fn database_errors_are_not_leaked() {
    let (app, _) = setup();
    let (status, body) = call(&app, authed("GET", "/api/v1/items", None)).await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body["error"], "Internal database error");
}

#[tokio::test]
async fn validation_errors_use_the_envelope() {
    let (app, _) = setup();
    let req = authed(
        "POST",
        "/api/v1/items",
        Some(serde_json::json!({ "name": "  " })),
    );
    let (status, body) = call(&app, req).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"], "name must not be empty");
}

#[tokio::test]
async fn metrics_and_docs_are_served() {
    let (app, _) = setup();
    // Generate one tracked request first.
    let _ = call(&app, get("/api/v1/items")).await;

    let (status, body) = call(&app, get("/metrics")).await;
    assert_eq!(status, StatusCode::OK);
    let text = body.as_str().unwrap();
    assert!(text.contains("service_info"), "{text}");
    assert!(text.contains("http_requests_total"), "{text}");

    let (status, body) = call(&app, get("/api-docs/openapi.json")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["paths"]["/api/v1/items"].is_object());
}

#[tokio::test]
async fn responses_carry_a_request_id() {
    let (app, _) = setup();
    let res = tower::ServiceExt::oneshot(app, get("/health"))
        .await
        .unwrap();
    assert!(res.headers().contains_key("x-request-id"));
}
