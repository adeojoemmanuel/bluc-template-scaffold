# template-package

A template for a shared Go module. It is the Go counterpart of [rust/template-package](../../rust/template-package/) and [nodejs/template-package](../../nodejs/template-package/), and uses the same lint setup as [go/template-service](../template-service/). It has no dependencies outside the standard library. Replace the example code with your module's own, and change the module path in [go.mod](go.mod).

The example exports are real helpers that Bluchain services can use:

```go
import templatepackage "github.com/adeojoemmanuel/bluc-template-scaffold/go/template-package"

// Retry 5xx responses with backoff; return 4xx at once.
item, err := templatepackage.Do(ctx, templatepackage.DefaultPolicy,
	func(ctx context.Context, attempt int) (Item, error) {
		res, err := callService(ctx) // your HTTP call
		if err != nil {
			return Item{}, err
		}
		defer res.Body.Close()
		var body templatepackage.Response[Item]
		if err := json.NewDecoder(res.Body).Decode(&body); err != nil {
			return Item{}, templatepackage.Permanent(err)
		}
		item, err := body.Unwrap() // data, or *ServiceError with the service's message
		if err != nil && res.StatusCode < 500 {
			return Item{}, templatepackage.Permanent(err)
		}
		return item, err
	})
```

| Export | What it does |
|---|---|
| `Response[T]`, `OK`, `Fail` | The `{success, data, error}` envelope, and builders for it |
| `Response.Unwrap` | Returns `data`, a `*ServiceError` with the service's message, or `ErrMissingData` |
| `Paginated[T]` | `{items, total, page, per_page}`, as list endpoints return it inside `data` |
| `Do`, `Retry` | Run an operation with exponential backoff and jitter until it succeeds, attempts run out or the context ends |
| `Policy`, `DefaultPolicy` | Attempts, initial and maximum delay. Default: 5 attempts, 200 ms doubling to 10 s |
| `Permanent` | Marks an error that should not be retried |

Runnable examples are in [example_test.go](example_test.go); `go test` checks their output, and `go doc` shows them.

## Layout

```
go.mod                 the module; Go 1.25 or later, no dependencies
doc.go                 package documentation
envelope.go  retry.go  the public API: everything exported is covered by semver
*_test.go              tests, and examples that double as documentation
CHANGELOG.md           one entry per release
```

## Develop

```bash
make test        # tests and examples with the race detector
make lint        # go vet and golangci-lint (every export needs a doc comment)
make doc         # show the documentation
```

## Use it from another module

Go fetches modules straight from the repository; there is no registry to publish to. Because the module lives in a subdirectory, its release tags are prefixed with that directory:

```bash
go get github.com/adeojoemmanuel/bluc-template-scaffold/go/template-package@v0.1.0
```

That resolves to the tag `go/template-package/v0.1.0`. If the repository is private, tell Go not to use the public proxy for it, and let git use your credentials:

```bash
go env -w GOPRIVATE=github.com/adeojoemmanuel/*
```

## Release

1. Update [CHANGELOG.md](CHANGELOG.md). Removing or changing anything exported is a breaking change: bump the major version (the minor version while it is v0). A v2 or later also needs `/v2` at the end of the module path.
2. Merge to `main`, then push a tag named `go/template-package/v<version>`, e.g. `git tag go/template-package/v0.1.1 && git push origin go/template-package/v0.1.1`.
3. The [release workflow](../../.github/workflows/go-template-package-release.yml) runs every check at that tag. Dependents can then `go get` the new version.
