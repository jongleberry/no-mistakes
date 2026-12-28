# `test-no-async-to-throw`

## Why

A synchronous throw matcher stops observing the callback when it returns.
An async function returns a promise even when it throws before its first
await. A negative assertion can therefore pass while a rejection goes unhandled.

Bun observes a rejection returned by a callback passed to `toThrow`. With `expect` from
`bun:test`, the rule leaves that callback alone and reports a promise passed directly,
such as `expect(redraw()).toThrow()` when `redraw` is async.

## Disallowed

```ts
import { expect } from "vitest";

async function redraw() {
  throw new Error("missing tile");
}
expect(() => redraw()).not.toThrow();
expect(redraw).toThrow();
expect(redraw).not.toThrowError();
```

## Allowed

```ts
await expect(redraw()).rejects.toThrow();
expect(() => JSON.parse("{")).toThrow();
```

This opt-in check recognizes local async functions and explicitly identified
module exports, including renamed imports and namespace members. It considers
direct calls and simple callbacks with a single call or return. It skips
unknown operations and leaves synchronous validation and promise matchers alone.
Both positive and negated `toThrowError` count when `expect` comes from Vitest.
Negative numbers and arrays of simple literals are safe to evaluate. Array
spreads can run an iterator, so the rule skips them.
A synchronous wrapper with complex arguments such as a nested call can throw
while computing those arguments, so the rule skips it.

## Reserved call names

Some tests receive a queue through a parameter with no import or return type. If a project reserves specific call names for async operations, `asyncCallNamePatterns` can enforce that convention in a narrow test override. For example, `["/^enqueue(?!.*BestEffort)[A-Z]/"]` matches `enqueueJob()` and `queue.enqueueJob(payload())` while skipping `enqueueJobBestEffort()`.

This option matches the local identifier or static method name on any receiver. It also checks complex arguments, which can throw synchronously. Enable it only where tests must evaluate those arguments separately. A direct local function known to be synchronous takes precedence. Leave the list unset to keep the default argument and import checks.

## Related rules

- [`test-no-unfailable-assertion`](test-no-unfailable-assertion.md)

## Options

Local async functions and inline parameter methods returning the global `Promise` need no configuration. Each `asyncImports` entry
selects an exact module `source` and export `name` before aliasing. Use
`default` for default imports. The list defaults to empty.

```json
{ "asyncImports": [{ "source": "tile-kit", "name": "render" }] }
```

`asyncImportPatterns` covers many exports and works beside `asyncImports`. Each
entry needs non-empty `sourceSpecifierPatterns` and `calleeNamePatterns`, and an
import must match one of each. A pattern is a glob (`*` stays within one path
segment, `**` crosses them) or a `/regex/`, tested against the import specifier
as written and the exported name (`default` for default imports). A pattern that
does not compile fails the rule when it loads.

```json
{
  "asyncImportPatterns": [
    { "sourceSpecifierPatterns": ["./jobs", "**/jobs"], "calleeNamePatterns": ["enqueue*"] }
  ]
}
```

## Fix

Await the rejection assertion or use `resolves` to check the expected fulfillment value.

## Suppression

Use `no-mistakes-disable-line` on the call or `no-mistakes-disable-file` at the top.
For one exception, place a directive above the call.

```ts
// no-mistakes-disable-next-line test-no-async-to-throw
expect(async () => {}).not.toThrow();
```
