# `no-mistakes/async-try-catch-return-await`

## Why

Returning a configured promise directly from a `try` skips that `try`'s local
`catch` when the promise later rejects. `return await` keeps the rejection in
the intended error boundary.

## Disallowed

```ts
import { enqueueEmail } from "@app/jobs";
import { handleRateLimit } from "@app/rate-limit";

async function sendEmail(user) {
  try {
    return enqueueEmail(user.id);
  } catch (error) {
    handleRateLimit(error);
  }
}
```

## Allowed

```ts
import { enqueueEmail } from "@app/jobs";
import { handleRateLimit } from "@app/rate-limit";

async function sendEmail(user) {
  try {
    return await enqueueEmail(user.id);
  } catch (error) {
    handleRateLimit(error);
  }
}
```

## Limits

`new (Promise as typeof Promise)(...)` is a promise constructor. An assertion around `await value` before `return value` handles that binding, so the return is not reported. Another file's re-export is not visible here. `import { handle } from "./barrel.mjs"` stays unreported when that barrel is `export { report as handle } from "@app/errors"` or `export * from "@app/errors"`. A parameter default such as `function run({ report } = errors)` is not judged, because the caller can pass a different object.

These calls return a value and never a promise, so returning them from a `try` is not
reported: `JSON.parse` without a reviver, `JSON.stringify`, `Boolean`, `Number` and `String`, the static
`Response.json`, `Response.redirect` and `Response.error`, and the static `NextResponse`
methods imported from `next/server`. A local binding named `Response` or `JSON` is not the
built-in one. Any other returned call is reported, because it may return a promise.

## Related rules

- [`async-call-disposition`](async-call-disposition.md) for all configured
  async calls, including non-returned calls.
- [`require-options-on-imported-call`](require-options-on-imported-call.md) for
  required options on imported, global, or receiver-shaped calls.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/async-try-catch-return-await.md)
