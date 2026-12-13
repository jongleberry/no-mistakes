# `no-mistakes/no-inline-noop-promise-catch`

## Why

A `.catch(() => {})` satisfies catch-presence linters without handling the
rejection. Failed work then looks complete. This rule requires observable
handling — a named handler, logging, reporting, a transform, or a rethrow —
so swallowed business failures stay reviewable.

The rule intentionally recognizes `.catch` and two-argument `.then` by syntax;
it does not prove that the receiver is a native `Promise`. Use the path and
callee allowlists for known custom APIs.

## Disallowed

```ts
saveUser(input).catch(() => {});
saveUser(input).catch(() => undefined);
saveUser(input).catch(() => {
  return;
});
saveUser(input).then(onSaved, () => void 0);
saveUser(input).catch(() => {
  "ignored";
});
```

## Allowed

```ts
saveUser(input).catch(logError);
saveUser(input).catch(function ignoreLockReleaseError() {});
saveUser(input).catch((error) => {
  report(error);
});
saveUser(input).catch((error) => {
  throw error;
});
saveUser(input).catch(() => null);
saveUser(input).catch(function* () {});
saveUser(input).catch(async function* () {});
```

## Limits

`const { catch: fail } = work; fail(() => {})` is not the same call: destructuring a method drops the receiver. A static computed `catch` key is still `catch`, and `allowedCalleeNamePatterns` matches a static computed callee such as `obj["cleanup" as const]()`. `.apply` with a non-literal argument list is not rewritten.

## Related rules

- [`async-call-disposition`](async-call-disposition.md) treats `.catch` as
  explicit promise disposition; it does not inspect whether the callback
  handles the rejection.
- [`async-try-catch-return-await`](async-try-catch-return-await.md) keeps
  configured rejections inside a `try`/`catch` boundary.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-inline-noop-promise-catch.md)
