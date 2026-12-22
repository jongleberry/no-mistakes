# `no-mistakes/postgres-no-pool-query-while-holding-client`

## Why

A node-postgres pool lends one client at a time from a fixed set of connections.
Code that still holds that client and then calls `pool.query` or `pool.connect`
asks the pool for a second connection. When every connection is already checked
out, each holder waits for a connection another holder will not return, and the
pool deadlocks. Run the query on the client that is already held.

The rule is best effort on a single file. For a plain checkout
(`const client = await pool.connect()`, including inside bare blocks), it
reports straight-line statement lists only: `pool.query`, `pool.connect`, or a
configured checkout helper on that same pool, with no branch, loop, or `try`
between them (`client.release()` in that list drops the hold; branches, loops,
and `try`/`finally` are skipped silently). In a configured `transactionHelpers`
callback, `if` and `try` blocks are scanned and the hold carries past loops and
`switch`, while loop and `switch` bodies are not scanned. Full control flow,
helpers, and cross-file calls belong to the Rust rule
[`postgres-held-client-imported-calls`](../../rules/postgres-held-client-imported-calls.md).

## Disallowed

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  await pool.query("select id from orders where id = $1", [id]);
  client.release();
}
```

Name a helper this file cannot see with `checkoutHelpers`. A call reports while
a client is held when a pool argument resolves to that pool:

```ts
import { Pool } from "pg";
import { loadHeldLines } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  await loadHeldLines(pool, id);
  client.release();
}
```

`extraModules` treats another package's `Pool` the same way:

```ts
import { Pool } from "@example/pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  await pool.query("select id from orders where id = $1", [id]);
  client.release();
}
```

## Allowed

Query the held client, and release it in `finally`. A later `pool.query` is
outside the checkout:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    return await client.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
```

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  let row: unknown;
  try {
    row = await client.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
  return pool.query("select id from orders where id = $1", [id]);
}
```

A query on a different pool does not take a second connection from the pool
that issued the client:

```ts
import { Pool } from "pg";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

export async function loadOrder(id: string) {
  const client = await orders.connect();
  try {
    return await audit.query("insert into audit(order_id) values ($1)", [id]);
  } finally {
    client.release();
  }
}
```

An imported helper that does not receive the held pool stays quiet. The rule
does not read `./order-lines`:

```ts
import { Pool } from "pg";
import { formatOrder, loadLines } from "./order-lines";

const orders = new Pool({ host: "orders.example.invalid" });
const audit = new Pool({ host: "audit.example.invalid" });

export async function loadOrder(id: string) {
  const client = await orders.connect();
  try {
    await loadLines(audit, id);
    return await formatOrder(id);
  } finally {
    client.release();
  }
}
```

A configured transaction callback may use the client it was given:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string, withTransaction: Function) {
  return withTransaction(pool, async (tx: { query: Function }) => {
    return tx.query("select id from orders where id = $1", [id]);
  });
}
```

A same-file function is judged by its body. Listing its name in
`checkoutHelpers` does not flag it when that body does not check out a
connection:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function loadHeldLines(id: string) {
  return id;
}

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    return await loadHeldLines(id);
  } finally {
    client.release();
  }
}
```

Each `createPool()` call that returns `new Pool()` is its own pool. A query on
the other pool is allowed. A same-file function that returns a pool it closed
over is that pool, including `getPool().query`. A function that returns a
parameter uses the pool passed at that call. A factory in another file is a
pool only when `poolFactories` names it:

```ts
import { Pool } from "pg";

function createPool(host: string) {
  return new Pool({ host });
}

const orders = createPool("orders.example.invalid");
const audit = createPool("audit.example.invalid");

export async function loadOrder(id: string) {
  const client = await orders.connect();
  try {
    return await audit.query("insert into audit(order_id) values ($1)", [id]);
  } finally {
    client.release();
  }
}
```

A query before `connect` is not holding a client yet. `console.log` and a
`query` taken from the held client are not a second checkout.

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  console.log(id);
  await pool.query("select id from orders where id = $1", [id]);
  const client = await pool.connect();
  try {
    const { query } = client;
    return await query.call(client, "select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
```

An awaited `fetch` is not a second checkout from the pool, so this rule stays
quiet.
[`postgres-no-external-call-while-holding-client`](postgres-no-external-call-while-holding-client.md)
reports that call.

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
```

## Options

```js
{
  "no-mistakes/postgres-no-pool-query-while-holding-client": [
    "error",
    {
      transactionHelpers: ["withTransaction"],
      checkoutHelpers: ["loadHeldLines"],
      poolFactories: ["createPool"],
      extraModules: ["@example/pg"],
    },
  ],
}
```

`checkoutHelpers` is an optional array of function names this file does not
define. A call to one of those names reports when an argument resolves to the
held client's pool (including through a same-file wrapper that passes the pool
along). Calls that pass a different known pool or do not resolve to a held pool
stay quiet. A same-file function with that name is judged by its body instead.
Default `[]`.

`extraModules` is an optional array of exact module names whose `Pool`
constructor counts as node-postgres. It adds to the built-in `pg` module.
Default `[]`.

`poolFactories` is an optional array of call names that return a pool,
including a factory imported from another file. Each call site is a separate
pool. A same-file function that returns `new Pool()` is recognized without
this option, and each of its calls is a separate pool. A same-file function
that returns a pool it closed over keeps that pool. Default `[]`.

`transactionHelpers` is an optional array of call names whose callback holds a
client. The callback's first parameter is that client. The pool is the pool
argument passed beside the callback. Default `[]`, so `pool.connect()` is the
only checkout the rule assumes.

The rule is opt-in. `configs.recommended` and `configs.strict` do not enable
it. There is no autofix.

## Fix

Pass the held client into the query, or release that client before asking the
pool for more work. Put `client.release()` in `finally` so a thrown error
returns the connection. For a transaction callback, call `query` on the
callback's client rather than on the pool.

## Limits

The rule follows direct calls on a known pool, including string-literal
members, inside straight-line statement lists, bare blocks, and configured
`transactionHelpers` callbacks. It skips destructured methods and calls through
helper bodies. For a plain `pool.connect()` checkout it skips branches, loops,
and `try`/`finally`; in a `transactionHelpers` callback it scans `if` and `try`
blocks and carries the hold past loops and `switch`, while leaving loop and
`switch` bodies not scanned. Use
[`postgres-held-client-imported-calls`](../../rules/postgres-held-client-imported-calls.md)
for full control flow and helper analysis.

## Suppression

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  // no-mistakes-disable-next-line postgres-no-pool-query-while-holding-client
  await pool.query("select id from orders where id = $1", [id]);
  client.release();
}
```

```ts
// no-mistakes-disable-file postgres-no-pool-query-while-holding-client
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  await pool.query("select id from orders where id = $1", [id]);
  client.release();
}
```

## Related rules

- [`postgres-no-external-call-while-holding-client`](postgres-no-external-call-while-holding-client.md)
  rejects an awaited call outside Postgres while the client is still held.
- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  `BEGIN`, `COMMIT`, and `ROLLBACK` in one helper.
- [`postgres-pool-requires-error-listener`](postgres-pool-requires-error-listener.md)
  requires an idle-client error listener beside each pool.
