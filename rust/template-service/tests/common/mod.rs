#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use template_service::config::AppConfig;
use template_service::events::LogPublisher;
use template_service::kit::config::{
    HttpConfig, KitConfig, LogFormat, ShutdownConfig, TelemetryConfig,
};
use template_service::kit::db::DbConfig;
use template_service::kit::{service_info, Shutdown, Telemetry};
use template_service::{http_server, AppState};
use tower::ServiceExt;

pub const API_KEY: &str = "test-key";

pub fn config(database_url: &str, schema: &str) -> AppConfig {
    AppConfig {
        kit: KitConfig {
            service: service_info!(),
            http: HttpConfig {
                host: "127.0.0.1".into(),
                port: 0,
                request_timeout: Duration::from_secs(5),
            },
            telemetry: TelemetryConfig {
                log_format: LogFormat::Pretty,
                default_log_filter: "warn".into(),
                metrics_enabled: true,
            },
            shutdown: ShutdownConfig {
                drain: Duration::ZERO,
                timeout: Duration::from_secs(1),
            },
        },
        db: DbConfig {
            url: database_url.into(),
            schema: schema.into(),
            max_connections: 2,
            min_connections: 0,
            acquire_timeout: Duration::from_secs(1),
            run_migrations: true,
        },
        kafka: None,
        service_api_key: API_KEY.into(),
        worker_interval: Duration::from_secs(60),
        consume_topics: vec![],
    }
}

pub fn app(
    config: &AppConfig,
    pool: sqlx::PgPool,
    telemetry: &Telemetry,
    shutdown: &Shutdown,
) -> Router {
    let state = AppState {
        pool,
        events: Arc::new(LogPublisher),
    };
    http_server(config, telemetry, state).into_router(shutdown)
}

pub async fn call(app: &Router, req: Request<Body>) -> (StatusCode, Value) {
    let res = app.clone().oneshot(req).await.expect("request failed");
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, body)
}

pub fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

pub fn authed(method: &str, uri: &str, body: Option<Value>) -> Request<Body> {
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-api-key", API_KEY)
        .header("content-type", "application/json");
    match body {
        Some(b) => builder.body(Body::from(b.to_string())).unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    }
}
