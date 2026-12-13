# `no-mistakes/no-unbounded-drain-loop`

## Options

The rule is opt-in.

```js
{
  "no-mistakes/no-unbounded-drain-loop": ["error", { importSpecifier: "@example/db" }],
}
```

- `importSpecifier` selects the database wrapper. `executorNames` defaults to
  `["query", "read", "write"]` for a configured module. Supply at least one of
  these options.
- `executorFactoryNames` and `executorTypeNames` select scoped executors.
  Both default to empty lists.
- `trustedSqlTags` with `module` and `name` is accepted for shared executor
  configuration. The rule classifies the awaited executor and its result.
- `unanalyzable` controls diagnostics for dynamic executor modules.
  `advise` (default) and `report` emit a diagnostic, and `ignore` silences it.

## Fix

Add a maximum batch count to the loop condition or break on a deadline.
Keep the empty-result break so the loop can finish early.

## Suppression

Record why an intentional drain is safe to run without a local cap.

```ts
import { write } from "@example/db";

// no-mistakes-disable-next-line no-unbounded-drain-loop
for (;;) {
  const { rowCount } = await write(jobBatch);
  if (!rowCount) break;
}
```

The rule also accepts `no-mistakes-disable-file` and `no-mistakes-disable-line`.
