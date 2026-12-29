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

## Options

Enable this rule explicitly. The optional integer `minRun` defaults to `3` and accepts values of at least `2`. It counts qualifying awaits in expression statements, single variable declarations initialized by an await, and direct assignments to local bindings. A different statement form or a write inside an await operand ends a run. The rule leaves a run alone if a statement uses an earlier result binding or a non-leading await has a conditional or short-circuit expression.

Use `ignoreCallees` (default `[]`) to end a run before an awaited gate and resume counting after it. Strings match the local function or final static method name. For an import selector, match the exact module specifier (`source`) and exported name (`imported`) (use `default` for a default import). Import aliases match. Shadowed bindings and other modules do not.

```json
{
  "minRun": 2,
  "ignoreCallees": [{ "source": "./auth", "imported": "requireAdmin" }]
}
```

## Fix

Keep browser actions in order. A direct `@playwright/test` callback whose entire flow is recognized and includes navigation or a user action is exempt.

Use `Promise.all` when the operations can safely run concurrently. Use a helper or one query when the underlying operation supports batching. Check any ordering requirements that depend on side effects, since this rule only checks local bindings.

## Suppression

Put the directive on the first statement of the run.

```js
async function prepare() {
  // no-mistakes-disable-next-line no-sequential-independent-awaits -- each step changes shared state
  await openSession();
  await configureSession();
  await persistSession();
}
```

## Related rules

- [no-consecutive-unbatched-reads](no-consecutive-unbatched-reads.md)
- [await-array-methods](await-array-methods.md)
