use crate::kit::error::ok;
use crate::kit::{ApiError, ApiResponse, ApiResult, PaginatedResponse, Pagination};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::db::items::{self, Item};
use crate::events::topics;
use crate::AppState;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateItemRequest {
    #[schema(example = "first item")]
    pub name: String,
    pub description: Option<String>,
}

/// Create an item and publish `template-service.item.created`.
#[utoipa::path(
    post,
    path = "/api/v1/items",
    tag = "Items",
    request_body = CreateItemRequest,
    responses(
        (status = 201, description = "Item created", body = ApiResponse<Item>),
        (status = 400, description = "Invalid request"),
        (status = 401, description = "Missing or invalid API key"),
        (status = 409, description = "An item with this name exists")
    ),
    security(("ApiKeyAuth" = []))
)]
pub async fn create(
    State(state): State<AppState>,
    Json(req): Json<CreateItemRequest>,
) -> Result<(StatusCode, Json<ApiResponse<Item>>), ApiError> {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(ApiError::BadRequest("name must not be empty".into()));
    }

    let item = items::insert(&state.pool, name, req.description.as_deref()).await?;
    metrics::counter!("template_service_items_created_total").increment(1);

    // The item is already committed; a failed publish is logged, not
    // returned. For guaranteed delivery use a transactional outbox table.
    let event = json!({ "id": item.id, "name": item.name, "created_at": item.created_at });
    if let Err(e) = state
        .events
        .publish(topics::ITEM_CREATED, &item.id.to_string(), &event)
        .await
    {
        tracing::error!(item_id = %item.id, error = %e, "publishing item.created failed");
    }

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(item))))
}

/// List items, newest first.
#[utoipa::path(
    get,
    path = "/api/v1/items",
    tag = "Items",
    params(
        ("page" = Option<usize>, Query, description = "Page number, from 1"),
        ("per_page" = Option<usize>, Query, description = "Items per page, 1-100 (default 20)")
    ),
    responses(
        (status = 200, description = "A page of items", body = ApiResponse<PaginatedResponse<Item>>),
        (status = 401, description = "Missing or invalid API key")
    ),
    security(("ApiKeyAuth" = []))
)]
pub async fn list(
    State(state): State<AppState>,
    Query(paging): Query<Pagination>,
) -> ApiResult<PaginatedResponse<Item>> {
    let (page, per_page, offset) = paging.resolve();
    let (rows, total) = items::list(&state.pool, per_page as i64, offset).await?;
    ok(PaginatedResponse::new(rows, total, page, per_page))
}

/// Get one item.
#[utoipa::path(
    get,
    path = "/api/v1/items/{id}",
    tag = "Items",
    params(("id" = Uuid, Path, description = "Item id")),
    responses(
        (status = 200, description = "The item", body = ApiResponse<Item>),
        (status = 401, description = "Missing or invalid API key"),
        (status = 404, description = "No such item")
    ),
    security(("ApiKeyAuth" = []))
)]
pub async fn get(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Item> {
    let item = items::get(&state.pool, id)
        .await?
        .ok_or_else(|| ApiError::NotFound(format!("item {id} not found")))?;
    ok(item)
}
