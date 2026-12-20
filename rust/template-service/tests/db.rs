//! End-to-end through Postgres. Runs only when `TEST_DATABASE_URL` is set:
//!
//! ```sh
//! docker compose up -d postgres
//! TEST_DATABASE_URL=postgres://bluchain:bluchain@localhost:5432/bluchain cargo test -p template-service
//! ```
//!
//! Each run uses a fresh schema, so it never touches real data.

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;
use template_service::kit::{db, telemetry, Shutdown};
use template_service::MIGRATOR;

#[tokio::test]
async fn items_round_trip_in_own_schema() {
    let Ok(url) = std::env::var("TEST_DATABASE_URL") else {
        eprintln!("TEST_DATABASE_URL not set; skipping");
        return;
    };
    let schema = format!("test_{}", uuid::Uuid::new_v4().simple());
    let cfg = config(&url, &schema);
    let pool = db::connect_and_migrate(&cfg.db, &MIGRATOR).await.unwrap();
    let telemetry = telemetry::init(&cfg.kit).unwrap();
    let app = app(&cfg, pool.clone(), &telemetry, &Shutdown::new());

    let (status, _) = call(&app, get("/ready")).await;
    assert_eq!(status, StatusCode::OK);

    let (status, created) = call(
        &app,
        authed("POST", "/api/v1/items", Some(json!({ "name": "widget" }))),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let id = created["data"]["id"].as_str().unwrap().to_string();

    let (status, _) = call(
        &app,
        authed("POST", "/api/v1/items", Some(json!({ "name": "widget" }))),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, got) = call(&app, authed("GET", &format!("/api/v1/items/{id}"), None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(got["data"]["name"], "widget");

    let (status, page) = call(&app, authed("GET", "/api/v1/items?per_page=5", None)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["data"]["total"], 1);

    // The table lives in the test schema, not in public.
    let in_schema: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_schema = $1 AND table_name = 'items')",
    )
    .bind(&schema)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(in_schema);

    sqlx::query(&format!("DROP SCHEMA \"{schema}\" CASCADE"))
        .execute(&pool)
        .await
        .unwrap();
}
