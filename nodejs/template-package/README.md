# @bluchain/template-package

A template for a shared TypeScript npm package. It builds ESM and CommonJS with type declarations for both, so it works with `import` and `require`, in NestJS services and plain Node alike. Replace the example code in [src/](src/) with your package's own, and rename it in [package.json](package.json).

The example exports are real helpers that Bluchain services can use:

```ts
import { ApiResponseError, retry, unwrap, type Paginated } from '@bluchain/template-package';

// Exponential backoff with jitter. Stops early on errors that won't pass on retry.
const items = await retry(
  async () => {
    const res = await fetch(`${baseUrl}/api/v1/items`, { headers: { 'X-API-KEY': apiKey } });
    // Returns `data`, or throws ApiResponseError with the service's error message.
    return unwrap<Paginated<Item>>(await res.json(), res.status);
  },
  {
    maxAttempts: 3,
    shouldRetry: (e) => !(e instanceof ApiResponseError && e.status !== undefined && e.status < 500),
    signal: AbortSignal.timeout(10_000),
  },
);
```

| Export | What it does |
|---|---|
| `retry(op, options)` | Retries an async operation with exponential backoff and ±25% jitter. Options: `maxAttempts`, `initialDelayMs`, `maxDelayMs`, `shouldRetry`, `onRetry`, `signal` |
| `backoffDelay(attempt, options)` | The delay `retry` uses, for your own loops |
| `ApiResponse<T>`, `Paginated<T>` | Types for the `{success, data, error}` envelope every service returns |
| `ok`, `fail` | Build an envelope |
| `isApiResponse`, `unwrap` | Check parsed JSON from another service, and get its `data` or throw `ApiResponseError` |

## Layout

```
src/index.ts          the public API: everything exported here is covered by semver
src/*.ts              implementation, with tests next to each file (*.test.ts)
tsup.config.ts        build: dist/index.js (ESM), dist/index.cjs (CJS), .d.ts and .d.cts
CHANGELOG.md          one entry per release
```

## Develop

Needs Node 22 or later.

```bash
npm ci
npm test               # vitest
npm run lint           # tsc, ESLint (strict, type-aware) and Prettier
npm run build          # dist/
npm run check:package  # publint and "are the types wrong", on the packed tarball
```

To try the package in a service before publishing, run `npm pack` here and `npm install ../path/to/bluchain-template-package-0.1.0.tgz` there.

## Release

1. Update [CHANGELOG.md](CHANGELOG.md) and bump the version: `npm version patch|minor|major --no-git-tag-version`. Removing or changing anything exported from `src/index.ts` is a major change.
2. Merge to `main`, then push a tag named `nodejs-template-package-v<version>`, e.g. `git tag nodejs-template-package-v0.1.1 && git push origin nodejs-template-package-v0.1.1`.
3. The [release workflow](../../.github/workflows/nodejs-template-package-release.yml) checks that the tag matches `package.json`, runs every check, and publishes with the `NPM_TOKEN` repository secret.

`publishConfig.access` is `restricted`, so a scoped package stays private on npm. To publish to GitHub Packages or a private registry instead, add `"registry": "<url>"` to `publishConfig` and change `registry-url` in the release workflow.
