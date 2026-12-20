//! Service-to-service API key auth.

use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{from_fn, Next};
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};

use crate::kit::response::ApiResponse;

pub trait RouterExt {
    /// Requires `X-API-KEY: <key>` or `Authorization: Bearer <key>` on every
    /// route added so far. Requests without a matching key get 401 in the
    /// standard envelope. An empty `key` rejects everything.
    fn require_api_key(self, key: impl Into<String>) -> Self;
}

impl<S> RouterExt for Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    fn require_api_key(self, key: impl Into<String>) -> Self {
        let expected: std::sync::Arc<str> = key.into().into();
        self.layer(from_fn(move |req: Request, next: Next| {
            let expected = expected.clone();
            async move {
                if api_key_matches(req.headers(), &expected) {
                    next.run(req).await
                } else {
                    unauthorized()
                }
            }
        }))
    }
}

/// True if the request carries `expected` in `X-API-KEY` or as a bearer token.
pub fn api_key_matches(headers: &HeaderMap, expected: &str) -> bool {
    if expected.is_empty() {
        return false;
    }
    let presented = headers
        .get("x-api-key")
        .or_else(|| headers.get("authorization"))
        .and_then(|v| v.to_str().ok())
        .map(|v| v.strip_prefix("Bearer ").unwrap_or(v).trim());
    match presented {
        Some(key) => constant_time_eq(key.as_bytes(), expected.as_bytes()),
        None => false,
    }
}

fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(ApiResponse::<()>::err(
            "Unauthorized: invalid or missing API key",
        )),
    )
        .into_response()
}

/// Compares without short-circuiting on the first differing byte, so response
/// timing doesn't reveal how much of a guessed key was right.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(name: &'static str, value: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(name, HeaderValue::from_str(value).unwrap());
        h
    }

    #[test]
    fn accepts_header_and_bearer() {
        assert!(api_key_matches(&headers("x-api-key", "s3cret"), "s3cret"));
        assert!(api_key_matches(
            &headers("authorization", "Bearer s3cret"),
            "s3cret"
        ));
        assert!(!api_key_matches(&headers("x-api-key", "wrong"), "s3cret"));
        assert!(!api_key_matches(&HeaderMap::new(), "s3cret"));
    }

    #[test]
    fn empty_expected_key_rejects_everything() {
        assert!(!api_key_matches(&headers("x-api-key", ""), ""));
    }
}
