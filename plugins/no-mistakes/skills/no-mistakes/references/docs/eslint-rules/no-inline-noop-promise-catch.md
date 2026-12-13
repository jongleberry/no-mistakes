# `no-mistakes/no-inline-noop-promise-catch`

## Options

- `checkedPathPatterns` limits checking to matching files. An empty list
  checks every file.
- `allowedPathPatterns` excludes matching files.
- `allowedCalleeNamePatterns` skips a no-op catch when the originating call's
  identifier or member name matches, walking through `.then` / `.finally` /
  `.catch` chains. A spelled `call` or `apply` member is that name before
  forwarding, so `client.call().catch(() => {})` matches `call`. Forwarding
  still sees `fetch` in `fetch.call(null, url).catch(() => {})`. Use this for
  named cleanup APIs such as `releaseLock()`.

Values are glob or `/regex/` strings. Invalid regex patterns are ignored.

A string or expression-free template `catch` or `then`, an optional call, `.call`, a literal-array `.apply`, and a non-null or type assertion around that method are the same call.

## Fix

Replace the inline no-op with a named handler, `onError`, logging, a returned
fallback, or a rethrow. Do not suppress a production swallow to keep a
catch-presence rule quiet.

A bare primitive literal, regular expression literal, or no-substitution
template literal inside a block is also a no-op: it is not the same as returning
that value from the callback. Interpolated and tagged templates remain allowed
because their expressions or tag can have observable behavior. A locally
shadowed `undefined` is treated as a fallback value. Generator callbacks are
allowed because calling them produces an iterator rather than an ignored
`undefined` result.

## Suppression

```ts
// eslint-disable-next-line no-mistakes/no-inline-noop-promise-catch -- best-effort cache warmup
warmup().catch(() => {});
```

`no-mistakes-disable-line`, `no-mistakes-disable-next-line`, and
`no-mistakes-disable-file` also suppress this rule when the comment names it.
Directive-looking string literals do not.
