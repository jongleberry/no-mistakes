# `no-mistakes/postgres-no-external-call-while-holding-client`

## Why

A checked-out node-postgres client keeps one pooled connection until
`release()`. An awaited call to a queue, Redis, `fetch`, S3, or an LLM client
holds that connection for the whole round trip. Under load the pool runs out
of connections and later checkouts wait.

The rule is best effort on a single file. It reports only an awaited external
call that sits in the same statement list as `const client = await pool.connect()`,
before `client.release()`, with no branch, loop, `try`, or nested block between
them. A call it cannot place on that straight line is skipped. Branches, loops,
`try`/`finally`, and helpers belong to the Rust rule
[`postgres-held-client-imported-calls`](../rules/postgres-held-client-imported-calls.md).

## Disallowed

`fetch` while `client` is still held:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  await fetch("https://example.invalid/orders/" + id);
  client.release();
}
```

`try`/`finally` is not straight-line, so this lint skips it. The Rust rule
reports `return await fetch(...)` inside `try` because `finally` has not
released the client yet:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    return await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
```

A BullMQ queue and an ioredis client are outside Postgres:

```ts
import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await queue.add("publish", { id });
  } finally {
    client.release();
  }
}
```

```ts
import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await redis.set("order:" + id, "1");
  } finally {
    client.release();
  }
}
```

A configured transaction callback holds the client too:

```ts
import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

export async function publishOrder(id: string, withTransaction: Function) {
  return withTransaction(pool, async (tx: { query: Function }) => {
    await tx.query("select id from orders where id = $1", [id]);
    await redis.set("order:" + id, "1");
  });
}
```

`externalModules` adds a module to the built-in list:

```ts
import { Metrics } from "@example/metrics";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const metrics = new Metrics();

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await metrics.flush(id);
  } finally {
    client.release();
  }
}
```

## Allowed

Query on the held client, then release before `fetch`:

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
  await fetch("https://example.invalid/orders/" + id);
}
```

`return fetch(...)` starts the request and does not wait. `finally` can
release the client before the response arrives. `console.log` is not outside
Postgres. `pool.query` is a second checkout, which the pool rule reports, so
this rule stays quiet.

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  console.log(id);
  const client = await pool.connect();
  try {
    await pool.query("select id from orders where id = $1", [id]);
    return fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
```

A helper imported from another file stays quiet. This rule does not read that
file.

```ts
import { Pool } from "pg";
import { notify } from "./notify";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    return await notify(id);
  } finally {
    client.release();
  }
}
```

`allowModules` removes a module that `externalModules` added, and
`allowReceivers` names a receiver this file cannot see:

```ts
import { Logger } from "@example/logger";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const logger = new Logger();

export async function publishOrder(id: string, audit: { flush(id: string): Promise<void> }) {
  const client = await pool.connect();
  try {
    await logger.write(id);
    await audit.flush(id);
  } finally {
    client.release();
  }
}
```

## Options

```js
{
  "no-mistakes/postgres-no-external-call-while-holding-client": [
    "error",
    {
      transactionHelpers: ["withTransaction"],
      externalModules: ["@example/metrics", "@example/logger"],
      allowModules: ["@example/logger"],
      allowReceivers: ["audit"],
      extraModules: ["@example/pg"],
      poolFactories: ["createPool"],
    },
  ],
}
```

`allowModules` is an optional array of exact module names removed from the
external list. Default `[]`.

`allowReceivers` is an optional array of callee names and receiver identifier
names that stay quiet, such as `fetch` or a local logger, including inside a
same-file helper. A receiver passed into that helper is matched by the
argument's name. Default `[]`.

`extraModules` is an optional array of exact module names whose `Pool`
constructor counts as node-postgres. It adds to the built-in `pg` module.
Default `[]`.

`externalModules` is an optional array of exact module names added to the
built-in external list: `bullmq`, `ioredis`, `redis`, `@valkey/valkey-glide`,
`@aws-sdk/client-s3`, and `openai`. Global `fetch` is always external.
Default `[]`.

`poolFactories` is an optional array of call names that return a pool,
including a factory imported from another file. A same-file function that
returns `new Pool()` is recognized without this option. Default `[]`.

`transactionHelpers` is an optional array of call names whose callback holds a
client. The callback's first parameter is that client. Default `[]`, so
`pool.connect()` is the only checkout the rule assumes.

The rule is opt-in. `configs.recommended` and `configs.strict` do not enable
it. There is no autofix.

## Fix

Release the client before the awaited call. Put `client.release()` in
`finally`, and move the queue, cache, HTTP, or SDK call to after that
`finally`. For a transaction callback, finish the Postgres work and let the transaction
helper return and release its client before starting the awaited external call.

## Limits

The rule is best effort on the single file it is linting and silently skips
constructs it cannot definitively judge. An import from a module that is not
external stays quiet, even when that helper would call Redis (for cross-module
analysis, enable the Rust `check` rule
[`postgres-held-client-imported-calls`](../rules/postgres-held-client-imported-calls.md)). A missing annotation on a parameter in
this file, a computed member of an unknown receiver, and a destructured method
are skipped silently without noise.

Only an awaited call counts, including a promise saved to a local binding and
awaited later (`const pending = fetch(url); await pending;`), and including
CommonJS `require` imports for external modules when `require` is not locally
shadowed. `return fetch(...)` without `await` does not.
`await (response = fetch(url))` and `await globalThis.fetch(url)` count.
`await (fetch(url), query)` does not count `fetch`, because only the last
expression of a sequence is awaited. `await (fetch(url) ? query : query)` does
not count `fetch` either, because a conditional's test is not awaited.
`await (flag ? fetch(url) : query)` does.
`globalThis.fetch` does not count when `globalThis` is a local binding.
`await Promise.all`, `await Promise.allSettled`, `await Promise.any`, and
`await Promise.race` count for array elements only when `Promise` is the
global binding. A type assertion on that array, such as `as const`, still
counts. `batch.all([fetch(url)])` does not await `fetch`. A `.then`,
`.catch`, or `.finally` attached to a call is not a second external call.
A same-file helper (including a method on a local object literal or a callback
invoked with `.call(...)`) is judged by the awaited calls in that function,
including arguments passed with that function and a wrapper that forwards both.
Two locals with the same name stay distinct. Passing a function to itself stops
expanding that cycle and still reports the other awaited calls in the function.
Repeated calls share one completed summary. A summary cut short by a recursive
cycle is not reused. A callback passed to `.map`, `.then`, or `setTimeout` is
not the held region, except a configured transaction callback and the callback
form of `pool.connect`.
A helper's `connection.connect()` is external when the argument is a known
external client, and stays quiet when that argument is a pool.

`release()` on only one branch of an `if`, or inside a loop, does not clear
the hold after that statement. A same-file helper that releases the client in
its straight-line prefix clears that hold before subsequent awaited calls in
its body and after returning. An immediately invoked function in this file is
walked with the caller's holds.

## Suppression

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    // no-mistakes-disable-next-line postgres-no-external-call-while-holding-client
    await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
```

```ts
// no-mistakes-disable-file postgres-no-external-call-while-holding-client
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
```

## Related rules

- [`postgres-no-pool-query-while-holding-client`](postgres-no-pool-query-while-holding-client.md)
  rejects `pool.query` and `pool.connect` while a client from that pool is held.
- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  `BEGIN`, `COMMIT`, and `ROLLBACK` in one helper.
