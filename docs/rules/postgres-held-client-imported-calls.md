# `postgres-held-client-imported-calls`

Reports calls to helpers in other repository modules that query or connect on
a node-postgres `Pool` while a client from that same pool is already held inside
a configured transaction callback.

This rule is off by default.

## Why and when

A node-postgres `Pool` lends one client at a time from a fixed set of
connections. Calling `pool.query` or `pool.connect` while a client from that
same pool is already checked out asks the pool for a second connection. Under
load, when every connection is already held, each holder waits for a connection
that another holder will not return, and the pool deadlocks.

The single-file ESLint rule
[`postgres-no-pool-query-while-holding-client`](../eslint-rules/postgres-no-pool-query-while-holding-client.md)
catches same-file queries and helpers without parsing across imports. Enable
`postgres-held-client-imported-calls` in `no-mistakes check` to catch
cross-module chains where an imported helper queries the held pool either
through a parameter or through a closed-over module pool binding.

## What it catches

While inside the inline callback of a configured `transactionHelpers` entry, the
rule reports a call whose resolved callee lives in another repository module
when:

- The call passes the held pool to a parameter on which the helper (directly or
  transitively through other repository helpers) calls `.query` or `.connect`.
- The helper (directly or transitively) calls `.query` or `.connect` on that
  same held pool through a closure (for example a shared `export const pool =
  new Pool(...)` imported by both modules).

Findings are reported at the call site inside the transaction callback with
target `held-pool-query`.

Pool identity tracks module-scope `const p = new Pool(...)` bindings where
`Pool` comes from `pg` or a module listed in `extraModules`, including pools
imported across repository modules and re-exports (such as barrel `index.ts`
files).

## What stays quiet

- Callees defined in the same file (owned by the single-file ESLint rule).
- Callees in external packages, unresolved calls, dynamic or computed callees,
  and ambiguous call targets (no `unanalyzable` noise).
- Helpers given a different pool or closing over a different pool.
- Helpers given the transaction callback's client parameter (`tx`).
- Calls after the transaction callback finishes.
- Calls inside transaction helpers not listed in `transactionHelpers`.
- Recursive helper cycles that do not query or connect on the held pool.

## Counterexample

```ts
// src/db.ts
import { Pool } from "pg";
export const pool = new Pool({ host: "example.invalid" });
```

```ts
// src/tx.ts
import type { Pool, PoolClient } from "pg";
export async function withTransaction<T>(
  pool: Pool,
  fn: (tx: PoolClient) => Promise<T>,
): Promise<T> {
  const client = await pool.connect();
  try {
    return await fn(client);
  } finally {
    client.release();
  }
}
```

```ts
// src/order-lines.ts
import type { Pool } from "pg";
export async function loadLines(db: Pool, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}
```

```ts
// src/orders.ts
import { pool } from "./db";
import { loadLines } from "./order-lines";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(pool, id); // reported: held-pool-query
  });
}
```

## Valid example

Pass the transaction client (`tx`) into the helper, or run the pool query after
the transaction finishes:

```ts
// src/db.ts
import { Pool } from "pg";
export const pool = new Pool({ host: "example.invalid" });
```

```ts
// src/tx.ts
import type { Pool, PoolClient } from "pg";
export async function withTransaction<T>(
  pool: Pool,
  fn: (tx: PoolClient) => Promise<T>,
): Promise<T> {
  const client = await pool.connect();
  try {
    return await fn(client);
  } finally {
    client.release();
  }
}
```

```ts
// src/order-lines.ts
import type { PoolClient } from "pg";
export async function loadLines(db: PoolClient, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}
```

```ts
// src/orders.ts
import { pool } from "./db";
import { loadLines } from "./order-lines";
import { withTransaction } from "./tx";

export async function loadOrder(id: string) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(tx, id);
  });
}
```

## Options and defaults

```yaml
rules:
  - rule: postgres-held-client-imported-calls
    scope: repository
    include: ["src/**/*.ts"]
    exclude: ["src/**/*.test.ts"]
    options:
      transactionHelpers:
        - module: src/tx.ts
          export: withTransaction
          poolArgument: 0
          callbackArgument: 1
      extraModules:
        - "@example/pg"
```

- `transactionHelpers` (default `[]`): array of `{ module, export,
  callbackArgument, poolArgument }` entries. `module` may be a package specifier
  (for example `"@example/tx"`) or a repository-relative file path (for example
  `"src/tx.ts"`), resolved through the import graph and re-exports.
  `callbackArgument` and `poolArgument` are distinct zero-based argument
  positions. At least one entry is required to establish a transaction hold
  scope.
- `extraModules` (default `[]`): additional module specifiers whose `Pool`
  export counts like `"pg"`.

Unknown option keys, empty `module`/`export`/`extraModules` entries, duplicate
`module`+`export` pairs, or equal `callbackArgument` and `poolArgument` values
fail configuration validation.

## Fix

Pass the held transaction client (`tx`) into the imported helper so it runs on
the already checked-out connection, or move the helper call outside the
transaction callback so it runs after the client is released.

## Suppression

Use standard `no-mistakes` suppression directives with the rule ID:

```ts
// no-mistakes-disable-next-line postgres-held-client-imported-calls
await loadLines(pool, id);

return loadLines(pool, id); // no-mistakes-disable-line postgres-held-client-imported-calls
```

Or suppress an entire file:

```ts
// no-mistakes-disable-file postgres-held-client-imported-calls
```

## Effort and analysis

Enabling `postgres-held-client-imported-calls` adds cross-module call and
value-flow facts to the shared request-scoped dependency graph. Per-callable
summaries are computed once bottom-up and memoized across the request.

## Related rules

- [`postgres-no-pool-query-while-holding-client`](../eslint-rules/postgres-no-pool-query-while-holding-client.md)
  covers same-file pool queries and checkouts in ESLint.
- [`postgres-no-external-call-while-holding-client`](../eslint-rules/postgres-no-external-call-while-holding-client.md)
  covers same-file awaited external calls while holding a client in ESLint.
- [`queue-no-enqueue-in-transaction`](queue-no-enqueue-in-transaction.md)
  rejects durable queue publishes inside a transaction callback.
