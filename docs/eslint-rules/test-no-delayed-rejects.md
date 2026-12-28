# `no-mistakes/test-no-delayed-rejects`

## Why

A promise can reject while a test coordinates another operation. Attach the
rejection observer before that coordination so a runner never sees the expected
rejection as unhandled.

With `expect` from `bun:test`, waiting for another operation before attaching `.rejects`
also leaves a window for an unhandled rejection.

## Disallowed

```ts
async function rejectsWhenLocked() {
  const update = updateCommunityAgentPrompt(input);
  await releaseLock();
  await expect(update).rejects.toMatchObject({ status: 403 });
}
```

The rule also recognizes the literal computed form and clean `expect.soft`:

```ts
async function rejectsWhenLockedSoft() {
  const update = updateCommunityAgentPrompt(input);
  await releaseLock();
  await expect.soft(update)["rejects"].toThrow();
}
```

An immutable promise alias does not restart the rejection window. The promise
can reject before the alias is declared:

```ts
async function rejectsThroughAlias() {
  const update = updateCommunityAgentPrompt(input);
  await releaseLock();
  const pending = update;
  await expect(pending).rejects.toThrow();
}
```

## Allowed

Capture the rejection immediately, then assert the non-rejecting capture after
coordination completes:

```ts
async function observesBeforeCoordination() {
  const update = updateCommunityAgentPrompt(input);
  const rejection = update.catch((error: unknown) => error);
  await releaseLock();
  await expect(rejection).resolves.toMatchObject({ status: 403 });
}
```

An assertion attached before any coordination await is also allowed:

```ts
async function assertsImmediately() {
  const update = updateCommunityAgentPrompt(input);
  await expect(update).rejects.toThrow();
}
```

Directly awaiting the promise or passing it directly in an array to built-in
`Promise.allSettled` also observes its rejection. The built-in `Promise.all`,
`any`, and `race` are recognized when their aggregate promise is immediately
awaited; otherwise that promise can become the new unhandled rejection.

The same promise, through its original binding or an immutable alias, may be
asserted later when it first receives an
unconditional, structurally non-rejecting `catch` or rejection-side `then`
handler. The recognized handler may return a literal, `void 0`, or nothing.
Returning the rejection reason, an identifier named `undefined`, or the result
of calling other code is not assumed safe because the discarded child promise
can itself reject unhandled.

## Limits

A renamed `expect`, a same-file immutable alias (including inside a function),
`v.expect`, and `expect(promise)["rejects"]` or an expression-free template key
are the same observer. `.call(null, promise)` and `.apply(null, [promise])`
forward that promise argument, including optional calls and static `"call"` /
expression-free template keys. An earlier forwarded matcher also attaches its
observer before a later coordination await.

Nested forwarding uses the function actually passed as the receiver:
`expect.call.call(expect, null, promise)` observes the promise, while
`expect.call.call(other, null, promise)` invokes `other` and cannot suppress a
later delayed `expect(promise).rejects` finding. The same call does not report
`unanalyzable` when `expect` comes from a non-static `require`, and neither does
a spread argument list such as `check.apply.call(other, null, [...items])`.
`check(promise).rejects` and `check.call(null, promise).rejects` still report
`unanalyzable`. A single `check.call(null, ...values)` does too, because the
spread does not change the invoked function. Nested forwarding such as
`check.call.call(other, ...values)` stays quiet when the receiver is not resolved. An extracted intrinsic such as
`const invoke = expect.call` is not itself an expectation binding.

A function has not started its promise yet, so `const run = async () => load()` followed by
`await expect(run).rejects` is not reported.

A computed identifier key is not static. `expect.poll` receives a callback,
including through an alias or forwarding call, and is not `expect(promise)`.
`expect.call(promise)` passes no expectation argument; `.apply` with an unknown
or spread argument list cannot establish which promise is observed.

`expect` brought in through another file is not visible here.

```ts
import { check } from "./barrel";
await check(update).rejects.toThrow();
```

`barrel` may be `export { expect as check } from "vitest"`.

## Related rules

- The Jest or Vitest `valid-expect` rule requires async matcher promises to be
  awaited.
- [`async-call-disposition`](async-call-disposition.md) requires configured
  production async calls to be explicitly handled.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/test-no-delayed-rejects.md)
