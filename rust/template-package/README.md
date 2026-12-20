# template-package

A template for a shared Rust library crate. It is the Rust counterpart of [nodejs/template-package](../../nodejs/template-package/) and uses the same conventions as [rust/template-service](../template-service/) (toolchain, formatting, lints). Replace the example code in [src/](src/) with your crate's own, and rename it in [Cargo.toml](Cargo.toml).

The example exports are real helpers that Bluchain services can use:

```rust
use std::time::Duration;
use template_package::{ApiResponse, Paginated, RetryPolicy, retry_if};

// Retry 5xx responses with backoff; return 4xx at once.
let page: Paginated<Item> = retry_if(
    &RetryPolicy::new(3, Duration::from_millis(200)),
    |e: &CallError| e.status >= 500,
    |_attempt| async {
        let res = client.get(url).header("X-API-KEY", &key).send().await?;
        let status = res.status().as_u16();
        let body: ApiResponse<Paginated<Item>> = res.json().await?;
        body.into_result().map_err(|e| CallError { status, message: e.to_string() })
    },
)
.await?;
```

| Export | What it does |
|---|---|
| `ApiResponse<T>` | The `{success, data, error}` envelope. `ApiResponse::ok(data)` and `ApiResponse::err(msg)` build one; `into_result()` returns `data` or an `EnvelopeError` |
| `Paginated<T>` | `{items, total, page, per_page}`, as list endpoints return it inside `data` |
| `retry(policy, op)`, `retry_if(policy, is_retryable, op)` | Run an async operation with exponential backoff and jitter. Feature `retry` (default), needs Tokio |
| `RetryPolicy` | Attempts, initial and maximum delay, multiplier. Defaults: 5 attempts, 200 ms doubling to 10 s |

## Layout

```
Cargo.toml  Cargo.lock    the crate; publish = false (see "Use it from another crate")
src/lib.rs                the public API: everything exported here is covered by semver
src/*.rs                  implementation, with unit tests in each file
tests/                    integration tests that use only the public API
examples/                 runnable examples: cargo run --example envelope
CHANGELOG.md              one entry per release
```

## Develop

```bash
make test        # tests with default features, then without them
make lint        # rustfmt + clippy -D warnings, with all features and none
make doc         # build and open the docs
make check       # everything CI runs, except the MSRV build
```

The minimum supported Rust version is 1.85 (`rust-version` in Cargo.toml). CI builds with it; raise it only in a minor or major release.

## Features

| Feature | Default | Adds |
|---|---|---|
| `retry` | Yes | `retry`, `retry_if`, `RetryPolicy`. Depends on `tokio` (time only) |

A crate that needs only the envelope types can turn it off: `default-features = false`. Gate any new optional dependency behind its own feature the same way.

## Use it from another crate

The crate is not published to a registry (`publish = false`). Other crates depend on a release tag in this repository:

```toml
[dependencies]
template-package = { git = "https://github.com/adeojoemmanuel/bluc-template-scaffold", tag = "rust-template-package-v0.1.0" }
```

Cargo finds the crate inside the repository by its package name. If the repository is private, let Cargo use your git credentials: set `net.git-fetch-with-cli = true` in `~/.cargo/config.toml` (and in CI).

To publish to a registry instead, remove `publish = false` (or set it to your registry's name) and add a `cargo publish` step to the release workflow.

## Release

1. Update [CHANGELOG.md](CHANGELOG.md) and bump `version` in Cargo.toml. Removing or changing anything exported from `src/lib.rs` is a breaking change: bump the major version (the minor version while it is 0.x).
2. Merge to `main`, then push a tag named `rust-template-package-v<version>`, e.g. `git tag rust-template-package-v0.1.1 && git push origin rust-template-package-v0.1.1`.
3. The [release workflow](../../.github/workflows/rust-template-package-release.yml) checks that the tag matches Cargo.toml and runs every check. Dependents can then move to the new tag.
