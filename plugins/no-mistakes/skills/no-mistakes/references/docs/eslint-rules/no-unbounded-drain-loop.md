# `no-mistakes/no-unbounded-drain-loop`

## Why

A database drain loop that stops only on an empty result can run indefinitely
while new work arrives. Give the loop a maximum batch count or a deadline.

The rule checks `for (;;)`, `while (true)`, and `do ... while (true)` with
an inline empty-result `break` or `return` following a directly awaited
configured executor. Both the `const` binding of the awaited result and the
empty-result guard must be direct statements of the loop body; when either sits
inside a nested block such as an `if`, the loop is not checked and produces no
diagnostic. It recognizes `rowCount` and `rows.length` on `const` result-object
bindings as well as destructured `const` bindings, so
`let result = await write(batch); if (!result.rowCount) break;` produces no
diagnostic. The supported empty-result tests are `!x`, `x === 0`, and
`0 === x`; loose equality such as `rowCount == 0` is not recognized, so that
loop is not checked. The guard must be an `if` whose only consequent statement
is `break` (unlabeled or labeled to exit the loop) or `return`, so
`if (!rowCount) { cleanup(); break; }` is not checked. An `else` branch on the
guard is checked like the rest of the body: it keeps the loop in this check
unless it contains a separate exit, such as a deadline `break`.

Any exit other than an empty-result `break` or `return` leaves the loop outside
this check: a `break`, `return`, or uncaught `throw`, or a labeled `continue`
that targets an enclosing loop. An exit does not count when an enclosing
`finally` cancels it with an unconditional `continue` (or branches that all
`continue`) or with a `continue` guarded by the same `const` condition as the
exit. Matching negated guards count as well. For example, both guards below
test `!active`, so the `finally` continues whenever the deadline break runs.
Only the empty-result exit remains, so the rule reports the loop.

```ts
import { write } from "@example/db";

for (;;) {
  const { rowCount } = await write(jobBatch);
  if (!rowCount) break;
  const active = Date.now() < deadline;
  try {
    if (!active) break;
  } finally {
    if (!active) continue;
  }
}
```

With opposite guards, the deadline break still exits the loop. When `!active`
is true, the `if (active)` in `finally` skips the `continue`, so the rule
allows this loop.

```ts
import { write } from "@example/db";

for (;;) {
  const { rowCount } = await write(jobBatch);
  if (!rowCount) break;
  const active = Date.now() < deadline;
  try {
    if (!active) break;
  } finally {
    if (active) continue;
  }
}
```

A `continue` guarded by a non-`const` binding (`let`, `var`, or imported) or
an unrelated condition also leaves the exit in place. Several empty-result
exits together still need a bound.

## Disallowed

```ts
import { write } from "@example/db";

for (;;) {
  const { rowCount } = await write(jobBatch);
  if (!rowCount) break;
}
```

## Allowed

```ts
import { write } from "@example/db";

for (let batch = 0; batch < MAX_BATCHES; batch += 1) {
  const { rowCount } = await write(jobBatch);
  if (!rowCount) break;
}
```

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

## Related rules

- [Bound concurrent mapped database queries](postgres-no-unbounded-query-fanout.md)
