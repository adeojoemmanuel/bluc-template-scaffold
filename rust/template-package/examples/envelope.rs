//! Builds a response the way a service handler would, and parses it back the
//! way a client would.
//!
//!     cargo run --example envelope

use template_package::{ApiResponse, Paginated};

fn main() {
    let page = Paginated {
        items: vec!["first", "second"],
        total: 2,
        page: 1,
        per_page: 20,
    };
    let body = serde_json::to_string_pretty(&ApiResponse::ok(page)).unwrap();
    println!("{body}");

    let parsed: ApiResponse<Paginated<String>> = serde_json::from_str(&body).unwrap();
    match parsed.into_result() {
        Ok(page) => println!("got {} of {} items", page.items.len(), page.total),
        Err(e) => println!("request failed: {e}"),
    }
}
