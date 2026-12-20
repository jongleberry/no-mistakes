# no-sequential-independent-awaits

## Why

Consecutive independent awaits serialize work that may be able to run concurrently or execute in one request.

The default threshold is three. With `minRun: 2` and `ignoreCallees: ["requireAdmin"]`, a gate such as `await requireAdmin()` or `await auth.requireAdmin()` ends a run so the rule never proposes batching it with the protected read. Names match the local function or final static method name. Awaiting an identifier or member such as `await params` or `await route.params` also ends a run because the promise may already be in flight.

## Disallowed

```js
async function load() {
  const settings = await readSettings();
  await readAccount();
  await readPreferences();
  return settings;
}
```

## Allowed

```js
async function load() {
  const [settings] = await Promise.all([readSettings(), readAccount(), readPreferences()]);
  return settings;
}
```

## Related rules

- [no-consecutive-unbatched-reads](no-consecutive-unbatched-reads.md)
- [await-array-methods](await-array-methods.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-sequential-independent-awaits.md)
