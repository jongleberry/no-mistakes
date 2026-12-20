# no-sequential-independent-awaits

## Why

Consecutive independent awaits serialize work that may be able to run concurrently or execute in one request.

Only awaited calls count. Awaiting an existing value such as `params` starts no new work. A configured authorization gate also ends the run so the rule never suggests starting a protected read alongside that gate.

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
