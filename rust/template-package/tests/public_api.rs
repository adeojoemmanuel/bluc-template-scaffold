//! Uses the crate the way a dependent service would: through its public API only.

use std::time::Duration;

use template_package::{ApiResponse, EnvelopeError, Paginated, RetryPolicy, retry_if};

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
struct Item {
    id: String,
    name: String,
}

/// Stands in for an HTTP call: fails with 503 twice, then returns a page.
fn fake_call(attempt: u32) -> (u16, &'static str) {
    if attempt < 3 {
        (503, r#"{"success":false,"error":"service unavailable"}"#)
    } else {
        (
            200,
            r#"{"success":true,"data":{"items":[{"id":"a1","name":"first"}],"total":1,"page":1,"per_page":20}}"#,
        )
    }
}

#[derive(Debug)]
struct CallError {
    status: u16,
    source: EnvelopeError,
}

#[tokio::test(start_paused = true)]
async fn retries_server_errors_then_unwraps_the_page() {
    let policy = RetryPolicy::new(5, Duration::from_millis(100));
    let page = retry_if(
        &policy,
        |e: &CallError| e.status >= 500,
        |attempt| async move {
            let (status, body) = fake_call(attempt);
            let response: ApiResponse<Paginated<Item>> =
                serde_json::from_str(body).expect("valid JSON");
            response
                .into_result()
                .map_err(|source| CallError { status, source })
        },
    )
    .await
    .expect("third attempt succeeds");

    assert_eq!(page.total, 1);
    assert_eq!(page.items[0].name, "first");
}

#[tokio::test(start_paused = true)]
async fn does_not_retry_client_errors() {
    let policy = RetryPolicy::new(5, Duration::from_millis(100));
    let mut calls = 0;
    let err = retry_if(
        &policy,
        |e: &CallError| e.status >= 500,
        |_| {
            calls += 1;
            async {
                let response: ApiResponse<Item> =
                    serde_json::from_str(r#"{"success":false,"error":"item not found"}"#).unwrap();
                response.into_result().map_err(|source| CallError {
                    status: 404,
                    source,
                })
            }
        },
    )
    .await
    .unwrap_err();

    assert_eq!(calls, 1);
    assert_eq!(err.source.to_string(), "item not found");
}
