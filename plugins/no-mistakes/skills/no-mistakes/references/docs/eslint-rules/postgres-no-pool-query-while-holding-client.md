# `no-mistakes/postgres-no-pool-query-while-holding-client`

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
