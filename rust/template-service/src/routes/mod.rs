//! HTTP routes. `/health`, `/ready` and `/metrics` come from src/kit;
//! this module adds the service's own API and its docs.

pub mod items;

use crate::kit::RouterExt;
use axum::routing::get;
use axum::Router;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::openapi::ApiDoc;
use crate::AppState;

pub fn router(state: AppState, api_key: &str) -> Router {
    let api_v1 = Router::new()
        .route("/items", get(items::list).post(items::create))
        .route("/items/{id}", get(items::get))
        .require_api_key(api_key);

    Router::new()
        .nest("/api/v1", api_v1)
        .with_state(state)
        // Public: interactive docs and the OpenAPI document.
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
}
