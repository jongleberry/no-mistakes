# `no-mistakes/no-fixed-string-catch-report`

## Why

A `catch` block that reports only a fixed string like `toast.error("Failed")`
and never uses the caught error hides the failure cause from logs, error
tracking, and callers. This opt-in rule flags configured reporter calls inside
a `catch` clause when every argument is a fixed string and the caught error
binding is never read in the catch body.

A log line or a rethrow of the error does not show the user why an operation failed.
An opt-in mode judges only the reporter call's own arguments.

## Disallowed

```ts
try {
  await run();
} catch (e) {
  toast.error("Failed");
}
```

```ts
try {
  await run();
} catch {
  toast.error("Failed", "Please retry");
}
```

## Allowed

```ts
try {
  await run();
} catch (e) {
  toast.error(e instanceof Error ? e.message : "Failed");
}
```

```ts
try {
  await run();
} catch (e) {
  toast.error("Failed");
  throw e;
}
```

```ts
try {
  await run();
} catch (e) {
  toast.error("Failed");
  const retry = () => logError(e);
  retry();
}
```

## Related rules

- [`no-inline-noop-promise-catch`](no-inline-noop-promise-catch.md) flags
  inline `.catch(() => {})` callbacks that ignore rejections.
- [`async-try-catch-return-await`](async-try-catch-return-await.md) keeps
  configured promise rejections inside a `try`/`catch` boundary.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-fixed-string-catch-report.md)
