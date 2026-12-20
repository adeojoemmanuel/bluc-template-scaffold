//! The response envelope every Bluchain service returns:
//! `{ "success": true, "data": T }` or `{ "success": false, "error": "..." }`.
//!
//! Use [`ApiResponse`] to build responses in a service and to parse
//! responses from another one.

use serde::{Deserialize, Serialize};

/// Standard API response wrapper. Empty fields are left out of the JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    /// `true` when the request succeeded and `data` is present.
    pub success: bool,
    /// The result, on success.
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub data: Option<T>,
    /// What went wrong, on failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

// `#[serde(default)]` on `data` would require `T: Default`.
fn none<T>() -> Option<T> {
    None
}

impl<T> ApiResponse<T> {
    /// A successful response carrying `data`.
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data: Some(data),
            error: None,
        }
    }

    /// A failed response carrying `message`.
    pub fn err(message: impl Into<String>) -> Self {
        Self {
            success: false,
            data: None,
            error: Some(message.into()),
        }
    }

    /// Returns `data` from a successful response, or the service's error.
    ///
    /// ```
    /// use template_package::{ApiResponse, EnvelopeError};
    ///
    /// let body = r#"{"success":false,"error":"item not found"}"#;
    /// let res: ApiResponse<u32> = serde_json::from_str(body).unwrap();
    /// assert_eq!(res.into_result(), Err(EnvelopeError::Failed("item not found".into())));
    /// ```
    pub fn into_result(self) -> Result<T, EnvelopeError> {
        match (self.success, self.data, self.error) {
            (true, Some(data), _) => Ok(data),
            (true, None, _) => Err(EnvelopeError::MissingData),
            (false, _, Some(error)) => Err(EnvelopeError::Failed(error)),
            (false, _, None) => Err(EnvelopeError::Failed("request failed".into())),
        }
    }
}

/// Why [`ApiResponse::into_result`] did not return data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeError {
    /// The service reported a failure, with its message.
    Failed(String),
    /// `success` was true but `data` was missing.
    MissingData,
}

impl std::fmt::Display for EnvelopeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Failed(message) => f.write_str(message),
            Self::MissingData => f.write_str("successful response has no data"),
        }
    }
}

impl std::error::Error for EnvelopeError {}

/// A page of results, as list endpoints return it inside `data`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paginated<T> {
    /// The items on this page.
    pub items: Vec<T>,
    /// Items across all pages.
    pub total: u64,
    /// This page's number, from 1.
    pub page: u64,
    /// Page size.
    pub per_page: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn omits_empty_fields() {
        assert_eq!(
            serde_json::to_value(ApiResponse::ok(1)).unwrap(),
            json!({ "success": true, "data": 1 })
        );
        assert_eq!(
            serde_json::to_value(ApiResponse::<()>::err("nope")).unwrap(),
            json!({ "success": false, "error": "nope" })
        );
    }

    #[test]
    fn parses_both_shapes_without_default_on_t() {
        #[derive(Debug, PartialEq, Deserialize)]
        struct Item {
            id: u32,
        }
        let ok: ApiResponse<Item> =
            serde_json::from_value(json!({ "success": true, "data": { "id": 7 } })).unwrap();
        assert_eq!(ok.into_result(), Ok(Item { id: 7 }));

        let failed: ApiResponse<Item> =
            serde_json::from_value(json!({ "success": false, "error": "no" })).unwrap();
        assert_eq!(
            failed.into_result(),
            Err(EnvelopeError::Failed("no".into()))
        );
    }

    #[test]
    fn success_without_data_is_an_error() {
        let res: ApiResponse<u32> = serde_json::from_value(json!({ "success": true })).unwrap();
        assert_eq!(res.into_result(), Err(EnvelopeError::MissingData));
    }

    #[test]
    fn paginated_matches_the_service_shape() {
        let page = Paginated {
            items: vec!["a"],
            total: 1,
            page: 1,
            per_page: 20,
        };
        assert_eq!(
            serde_json::to_value(ApiResponse::ok(page)).unwrap(),
            json!({ "success": true, "data": { "items": ["a"], "total": 1, "page": 1, "per_page": 20 } })
        );
    }
}
