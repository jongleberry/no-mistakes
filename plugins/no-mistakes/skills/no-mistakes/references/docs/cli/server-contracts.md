# `no-mistakes server contracts`

Compare statically extracted client route references with server route handler
query parameter usage.

```sh
no-mistakes server contracts --format json
no-mistakes server contracts --format md
```

The report lists each extracted route, the query params the backend handler
appears to read, static client references with query strings (plus query-free
client references that match a SvelteKit or Astro filesystem endpoint), and
advisory mismatches where a client sends query params the matched handler does
not read. Matching accepts an omitted `:name?` route segment and reports the
same normalized route as a request that supplies it.

Inspect `diagnostics` in JSON or YAML for route warnings before concluding
a handler is missing. All CLI formats also send each warning once
to stderr. Warnings do not change the exit status.

This check is intentionally conservative. It compares native `fetch()` calls
only, not configured HTTP client helpers (`tests.playwright.httpClientHelpers`),
and does not emit configured-helper URL warnings. It only reports statically visible
route refs and statically visible query param reads such as `req.query.foo`,
destructuring from `req.query`, Hono `c.req.query("foo")`, and direct
`URLSearchParams(...).get("foo")` reads. A statically known HTTP method matches an exact-method route first, then a
`GET` route that serves implicit `HEAD` for `HEAD` requests, then a matching
`all` route, and finally a matching `*` route (such as a Remix route module or a
native handler without a method). For SvelteKit and Astro filesystem endpoints,
path specificity takes precedence over method fallback: static paths beat
compound segments, single parameters beat optional segments, and optional
segments beat rest catch-alls, while routes with segments after a rest or
optional parameter beat bare ones and exact paths beat trailing rest or
optional suffixes (for example, `/**/raw` beats `/**`, `[[a]]/[[b]]/about`
beats `[[a]]/[[b]]`, and `/docs` beats `/docs/**`), so a concrete `ALL` or
`fallback` endpoint beats a dynamic `GET` route on that path. `all`, `*`, and
SvelteKit/Astro routes
whose query parameters were never extracted do not report mismatches for known
methods. The
trade-off is that an `all` handler that visibly reads no query parameters is not
checked for mismatches, so catch-all proxies whose delegated handlers were not
read do not produce false positives. When a
`fetch()` call's HTTP method cannot be determined statically, a query parameter
missing from every route matching that path is still reported in `mismatches`
unless a matching `all`, `*`, or SvelteKit/Astro route is present, in which case missing
parameters go to `unjudged`; any parameter that only some methods on that path
accept is also reported in `unjudged` with reason `"unknown-fetch-method"`.

Key options: `--root`, `--tsconfig`, repeatable `--filter`, `--format`,
`--json`, and `--timings`.

Node API: `serverContracts(options)`. Passing a file in `files` or `roots`
that does not exist (and is not a deleted file known to Git) rejects with
`not a file: <path>`; `filters` globs are not checked as file paths. See
[paths that do not exist](README.md#paths-that-do-not-exist).

For explicitly declared JSON payload schemas, configure
[declared-payload-compatibility](../../rules/declared-payload-compatibility.md) and
run `no-mistakes check`. Declaration compatibility is a separate opt-in check.

For NestJS, check the handler parameter decorators. Only static keys on
`Query` imported from `@nestjs/common` count. Whole-object and dynamic
access can still produce advisory mismatches.

Import `createMiddleware` from `hono/factory` and pass the local binding
directly, as in `app.get("/parks", select, list)`. A literal
`c.req.query("area")` in the callback assigned via
`const select = createMiddleware(...)` contributes `area` to that route.
