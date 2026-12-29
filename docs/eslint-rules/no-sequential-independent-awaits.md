# no-sequential-independent-awaits

## Why

Consecutive independent awaits serialize work that may be able to run concurrently or execute in one request.

Awaiting an identifier or member read such as `params` or `route.params` ends a run and starts a fresh run on the next statement. Because the new run no longer includes the leading promise, splitting at `await params` can expose a previously hidden independent run afterward (for example `const { id } = await params; const user = await getUser(id); await getPosts(); await getTags();` reports the last three awaits even at the default `minRun`). Tagged queries and dynamic imports can start work and count toward the run. A configured authorization gate also ends the run so the rule never suggests starting a protected read alongside that gate.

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

In a direct `@playwright/test` callback, navigation and user actions change the
page that subsequent steps observe. When the Playwright flow analysis recognizes
the whole callback and finds either, the rule leaves its steps in order,
including steps inside awaited `expect(async () => { … }).toPass()` callbacks.
Running a click and its assertion together could check the page before the click.

## Related rules

- [no-consecutive-unbatched-reads](no-consecutive-unbatched-reads.md)
- [await-array-methods](await-array-methods.md)

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/no-sequential-independent-awaits.md)
