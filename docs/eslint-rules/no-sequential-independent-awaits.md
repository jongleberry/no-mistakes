# no-sequential-independent-awaits

## Why

Consecutive independent awaits serialize work that may be able to run concurrently or execute in one request.

Awaiting an identifier or member read such as `params` or `route.params` ends a run and starts a fresh run on the next statement. Because the new run no longer includes the leading promise, splitting at `await params` can expose a previously hidden independent run afterward (for example `const { id } = await params; const user = await getUser(id); await getPosts(); await getTags();` reports the last three awaits even at the default `minRun`). Tagged queries and dynamic imports can start work and count toward the run. A configured authorization gate also ends the run so the rule never suggests starting a protected read alongside that gate.

In read-only mode, the project identifies imports that can safely overlap. A
plain declaration between reads need not delay the next request, and returning
an object with an awaited field still serializes that request. A write, lock,
authorization call or unknown operation separates runs. Reads sharing a
transaction connection must stay in order.
The read-only mode also skips runs inside loops and inline callbacks passed
to calls or constructors. Even reads with no arguments can depend on the
current iteration or callback context.

```js
import { folders, entries, total } from "./catalog";

async function browse(id) {
  const names = await folders(id);
  const limit = 20;
  const rows = await entries(id, limit);
  return { names, rows, count: await total(id) };
}
```

With all three imports designated as reads, this reports one run. Inserting
`await authorize(id)` before loading the rows leaves two shorter runs below
the default threshold.

An awaited read also counts when the declaration extracts rows, as in
`const { rows: items } = await entries(id)`. Object and array patterns can
nest, rename bindings and collect rest elements. Defaults, computed keys and
destructuring a value without awaiting it end the run. Passing an extracted
binding to a later read makes that read dependent.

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
