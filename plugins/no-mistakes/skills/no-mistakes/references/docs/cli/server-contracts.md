# `no-mistakes server contracts`

Compare statically extracted client route references with server route handler
query parameter usage.

```sh
no-mistakes server contracts --format json
no-mistakes server contracts --format md
```

The report lists each extracted route, the query params the backend handler
appears to read, static client references with query strings, and advisory
mismatches where a client sends query params the matched handler does not read.
Matching accepts an omitted `:name?` route segment and reports the same
normalized route as a request that supplies it.

This check is intentionally conservative. It only reports statically visible
route refs and statically visible query param reads such as `req.query.foo`,
destructuring from `req.query`, Hono `c.req.query("foo")`, and direct
`URLSearchParams(...).get("foo")` reads.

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
