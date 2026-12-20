use crate::kit::{ApiResponse, PaginatedResponse};
use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};
use utoipa::{Modify, OpenApi};

use crate::db::items::Item;
use crate::routes::items::{self, CreateItemRequest};

/// Served at `/api-docs/openapi.json`, browsable at `/swagger-ui`.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "template-service",
        description = "Bluchain Rust service."
    ),
    paths(items::create, items::list, items::get),
    components(schemas(
        Item,
        CreateItemRequest,
        ApiResponse<Item>,
        PaginatedResponse<Item>,
        ApiResponse<PaginatedResponse<Item>>,
    )),
    tags((name = "Items", description = "Example resource: replace with the service's domain")),
    modifiers(&SecurityAddon)
)]
pub struct ApiDoc;

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "ApiKeyAuth",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new("X-API-KEY"))),
            );
        }
    }
}
