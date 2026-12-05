# `no-mistakes/postgres-no-pool-query-while-holding-client`

## Why

A node-postgres pool lends one client at a time from a fixed set of connections.
Code that still holds that client and then calls `pool.query` or `pool.connect`
asks the pool for a second connection. When every connection is already checked
out, each holder waits for a connection another holder will not return, and the
pool deadlocks. Run the query on the client that is already held.

The rule looks at one file. It does not open imports. An imported helper that
receives the held pool reports a cannot-determine warning; an imported helper
that does not receive the held pool stays quiet unless `checkoutHelpers` or
`poolFactories` names it.

## Disallowed

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
```

A same-file helper that reaches `query` or `connect` on the pool is the same
checkout. A configured transaction helper holds the client for its callback, so
passing the pool into that helper reports:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function loadLines(db: Pool, id: string) {
  return db.query("select id from order_lines where order_id = $1", [id]);
}

export async function loadOrder(id: string, withTransaction: Function) {
  return withTransaction(pool, async (tx: { query: Function }) => {
    await tx.query("select id from orders where id = $1", [id]);
    return loadLines(pool, id);
  });
}
```

Name a helper this file cannot see with `checkoutHelpers`. A call reports while
any client is held. It is definite when an argument is that pool, and a
cannot-determine warning when the helper may close over the pool:

```ts
import { Pool } from "pg";
import { loadHeldLines } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    return await loadHeldLines(pool, id);
  } finally {
    client.release();
  }
}
```

A destructured `query`, a `const query = pool.query` extraction, and a string
literal `pool["query"]` are the same checkout. A computed method name is a
cannot-determine warning, because the rule cannot see which method runs:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    const method = "query";
    return await pool[method]("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
```

An imported helper that receives the held pool reports a cannot-determine
warning, because the rule does not open `./order-lines` to check whether it
uses the pool or the held client:

```ts
import { Pool } from "pg";
import { loadLines } from "./order-lines";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    return await loadLines(pool, id);
  } finally {
    client.release();
  }
}
```

`extraModules` treats another package's `Pool` the same way:

```ts
import { Pool } from "@example/pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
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
define. A call to one of those names reports while a client is held, including
through a same-file wrapper that passes the pool along. A call that passes a
different known pool stays quiet. A same-file function with that name is judged
by its body instead. Default `[]`.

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

The rule judges the file it is linting. An import from another module is not
opened; passing the held pool to an imported helper reports a cannot-determine
warning, while imported helpers that do not receive the held pool stay quiet
unless `checkoutHelpers`, `poolFactories`, or `extraModules` names them.
A missing annotation on a parameter in this file, a pool binding with another
write, a mutated object-holder property (`holder.pool = other`), a computed
member, a nested or rest destructure, a complex local checkout wrapper, a
labeled `continue` while holding a client, a spread before a returned parameter,
and an unresolvable `finally` return override are cannot-determine warnings.

`release()` on only one branch of an `if` or a conditional expression leaves
the client held. `release()` on both branches of a conditional expression
clears it, while `||=`, `&&=`, and `??=` preserve the path that skips the
right-hand side. `release()` inside a `while` or `for` does not clear the hold
after the loop, because that loop may not run. `release()` in a `do…while` body
does, when the body always releases without a `break` that skips `release()`.
Loop `test` and `update` expressions are evaluated along loop entry and single
next-iteration revisits (including `continue`), though multi-iteration loop-carried
abstract interpretation beyond one revisit is out of scope. A `switch` case is
judged both as a direct jump and as fallthrough from the previous case.
`const alias = client; alias.release()` releases `client`, and reassigning a
client variable leaves any earlier outstanding checkout active under its alias
or acquisition until that client is released. A class `extends` expression and
all computed element keys run first while a held client is still held, followed
by static fields and static blocks in source order; instance fields and methods
do not inherit the outer hold. A labeled `break` resumes after that label.
A `try` block feeds holds acquired before potentially throwing operations into
`catch`, and passes abrupt `return` holds into `finally` without leaking them
past `finally`. A callback default runs when that argument is omitted or
`undefined`. A `with` object's expression runs while the client is held.
`pool.connect`'s callback keeps a hold from the point it was registered, and
only a callback release parameter (`done()`) that has not been reassigned clears it.
`const holder = { pool }; const alias = holder; alias.pool.query()` is the
same pool unless `holder` or `holder.pool` is written. A spread or computed
property on that object is cannot-determine. A callback passed to `.map`,
`.then`, or `setTimeout` is not treated as running while the client is held.
`pool.query.bind(pool)` is not followed. `query.call(pool)` and
`connect.call(pool)` count when the method was taken from that pool. A
comparison such as `client.release() === undefined` releases the client.
`flag && client.release()` does not, because the call can be skipped.
A `return` inside `while` or `for` is not a hold after the loop.

`const db = pool` is the same pool. `pool.connect((error, client, done) => {})`
holds `client` until `done()` or `client.release()`.
`const { release } = await pool.connect()` holds that client until `release()`.
`export default async () => {}` and `await (async () => { ... })()` are judged
with the caller's holds. A same-file helper that releases the client in its
straight-line prefix clears that hold before subsequent statements in the helper
and after returning, and omitted parameter defaults in helpers are checked when
the call omits them or passes `undefined`. A `Pool` or `pg.Pool` type
annotation, including `import type`, marks a parameter as a pool.

## Suppression

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    // no-mistakes-disable-next-line postgres-no-pool-query-while-holding-client
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
```

```ts
// no-mistakes-disable-file postgres-no-pool-query-while-holding-client
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
```

## Related rules

- [`postgres-no-external-call-while-holding-client`](postgres-no-external-call-while-holding-client.md)
  rejects an awaited call outside Postgres while the client is still held.
- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  `BEGIN`, `COMMIT`, and `ROLLBACK` in one helper.
- [`postgres-pool-requires-error-listener`](postgres-pool-requires-error-listener.md)
  requires an idle-client error listener beside each pool.
