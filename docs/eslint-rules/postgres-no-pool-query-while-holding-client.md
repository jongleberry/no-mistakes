# `no-mistakes/postgres-no-pool-query-while-holding-client`

## Why

A node-postgres pool lends one client at a time from a fixed set of connections.
Code that still holds that client and then calls `pool.query` or `pool.connect`
asks the pool for a second connection. When every connection is already checked
out, each holder waits for a connection another holder will not return, and the
pool deadlocks. Run the query on the client that is already held.

The rule looks at one file. It does not open imports. A helper defined in
another module stays quiet unless this file's options name it.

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

An imported helper stays quiet. The rule does not read `./order-lines`:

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

The rule judges the file it is linting. An import from another module is not a
pool checkout unless `checkoutHelpers`, `poolFactories`, or `extraModules`
names it. A missing annotation on a parameter in this file, a pool binding with
another write, a computed member, and a nested or rest destructure are
cannot-determine warnings.

`release()` on only one branch of an `if` or a conditional expression leaves
the client held. `release()` on both branches of a conditional expression
clears it. `release()` inside a `while` or `for` does not clear the hold after
the loop, because that loop may not run. `release()` in a `do…while` body
does, when the body always releases. A `switch` case is judged both as a
direct jump and as fallthrough from the previous case. `const alias = client;
alias.release()` releases `client`. A class `extends` expression and a computed
element key run while a client held at the class is still held. A static field
or static block does too, and a release there clears the hold for later static
elements and for code after the class. An instance field or method does not.
A labeled `break` resumes after that label, so a `switch` or loop does not
treat it as its own exit. A callback default runs when that argument is
omitted. A `with` object's expression runs while the client is held.
`pool.connect`'s callback keeps a hold from the point it was registered,
because a later `await` can run the callback before a release.
`const holder = { pool }; holder.pool.query()` is the same pool. A
spread or computed property on that object is cannot-determine. A callback
passed to `.map`, `.then`, or `setTimeout` is not treated as running while the
client is held. `pool.query.bind(pool)` is not followed. `query.call(pool)` and
`connect.call(pool)` count when the method was taken from that pool. A
comparison such as `client.release() === undefined` releases the client.
`flag && client.release()` does not, because the call can be skipped. A case
test runs only on the path that tests it, not on fallthrough. A `break` or
`continue` inside `try` stays that completion when `finally` completes
normally. A `return` inside `while` or `for` is not a hold after the loop.

`const db = pool` is the same pool. `pool.connect((error, client, done) => {})`
holds `client` until `done()` or `client.release()`.
`const { release } = await pool.connect()` holds that client until `release()`.
A later `for` or `while` iteration is judged when an earlier iteration still
holds a client. `export default async () => {}` and
`await (async () => pool.query())()` are judged. A straight-line same-file
call that releases the client clears that hold. A `Pool` or `pg.Pool` type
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
