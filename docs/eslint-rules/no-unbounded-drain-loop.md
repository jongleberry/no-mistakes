# `no-unbounded-drain-loop`

A database drain loop that stops only on an empty result can run indefinitely
while new work arrives. Give the loop a maximum batch count or a deadline.

The rule checks `for (;;)`, `while (true)`, and `do ... while (true)` with
an inline empty-result break following a directly awaited configured executor.
It recognizes `rowCount` and `rows.length` on the query result and on
destructured `const` bindings. A second explicit exit leaves the loop outside
this check.

## Counterexample

```ts
import { write } from "@example/db";

for (;;) {
  const { rowCount } = await write(jobBatch);
  if (!rowCount) break;
}
```

## Fix

```ts
import { write } from "@example/db";

for (let batch = 0; batch < MAX_BATCHES; batch += 1) {
  const { rowCount } = await write(jobBatch);
  if (!rowCount) break;
}
```

## Configuration

The rule is opt-in. Set `importSpecifier` to the database wrapper and use
`executorNames` for its configured exports. It uses the same executor options
as [`postgres-no-unbounded-query-fanout`](postgres-no-unbounded-query-fanout.md).

Use `no-mistakes-disable-file`, `no-mistakes-disable-line`, or
`no-mistakes-disable-next-line` with the rule ID to suppress an intentional loop.
