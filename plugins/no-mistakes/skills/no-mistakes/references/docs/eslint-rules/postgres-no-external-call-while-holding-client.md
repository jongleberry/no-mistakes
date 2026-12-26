# `no-mistakes/postgres-no-external-call-while-holding-client`

## Why

A checked-out node-postgres client keeps one pooled connection until
`release()`. An awaited call to a queue, Redis, `fetch`, S3, or an LLM client
holds that connection for the whole round trip. Under load the pool runs out
of connections and later checkouts wait.

The rule is best effort on a single file. It reports awaited external calls
while a client is held from a straight-line `const client = await pool.connect()`,
a configured `checkoutHelpers` call (including when its pool is imported), a
configured `transactionHelpers` callback, or a configured `transactionFactories`
call (`await using` or plain `const`/`let`, ending on scope exit for
`await using`, an awaited ending method defaulting to `commit`/`rollback`,
`release()`, the disposer, or an awaited configured `transactionEndHelpers`
call). Queries on the returned transaction handle stay quiet; same-file helpers
that await external calls are reported at the call site. Cross-file helpers,
loops, and pool-level write tracking belong to the Rust rule
[`postgres-held-client-imported-calls`](../../rules/postgres-held-client-imported-calls.md).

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

A BullMQ queue and an ioredis client are outside Postgres:

```ts
import { Queue } from "bullmq";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");

export async function publishOrder(id: string) {
  const client = await pool.connect();
  await queue.add("publish", { id });
  client.release();
}
```

```ts
import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

export async function publishOrder(id: string) {
  const client = await pool.connect();
  await redis.set("order:" + id, "1");
  client.release();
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
  await metrics.flush(id);
  client.release();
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

When `transactionEndHelpers` declares that `finalize` commits or rolls back the
transaction passed to it on every returning path before its promise resolves,
the awaited helper call ends that transaction hold. Relative `module` paths
(starting with `./` or `../`) are resolved relative to the linter working
directory and must match the resolved import path exactly (with script
extensions and `/index` stripped), while bare specifiers match only the exact
specifier string. Calls that are not awaited, conditional calls (including calls
inside loops, `switch`, or labeled statements), and calls passed a different or
shadowed transaction keep the held transaction live:

```ts
import { beginTransaction } from "./db";
import { finalize } from "./finalize";
import { send } from "vendor-sdk";

export async function handle() {
  await using query = await beginTransaction();
  await finalize(query);
  await send();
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
      transactionFactories: [
        { module: "./db", export: "beginTransaction", endMethods: ["commit", "rollback"] },
      ],
      transactionEndHelpers: [{ module: "./finalize", export: "finalize" }],
      checkoutHelpers: ["borrowClient"],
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

`checkoutHelpers` is an optional array of call names that check out a client
from a local or imported pool and return that client until `release()`. Default
`[]`.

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

`transactionFactories` is an optional array of entries with `module`, `export`,
optional `endMethods`, and optional `poolArgument` naming imported functions
that return a held transaction handle. The
hold runs from the awaited call to the end of the scope for `await using`, to
an awaited ending method (default `["commit", "rollback"]`), or to `release()`
or the disposer (`await tx[Symbol.asyncDispose]()` / `tx[Symbol.dispose]()`) for
a plain `const`/`let`. An ending method on only one branch leaves the hold live
on the other. `rollbackOnDispose` and `clientProperty` are accepted so one
configuration serves the CLI rules, and do not change this rule. Default `[]`.

`transactionEndHelpers` is an optional array of entries with `module`,
`export`, and optional `transactionArgument` (0-based argument index, default
`0`) naming imported functions that commit or roll back the transaction at that
argument before the returned promise resolves.

- `module`: relative paths (starting with `./` or `../`) are resolved relative
  to the linter working directory (`cwd`) with script extensions and `/index`
  stripped and must match the resolved import path exactly. Another folder with
  the same suffix (such as `./other/finalize`), or `./finalize` in a
  subdirectory when configured as `./finalize`, does not match. Bare/package
  specifiers match only the exact specifier string.
- `export` matches the exported name (or `"default"`), covering named, aliased,
  default, and namespace imports.
- Only an awaited call ends the hold; calls that are not awaited
  (`finalize(tx)`, `void finalize(tx)`, stored promises,
  `finalize(tx).then(...)`, `await Promise.all([finalize(tx)])`) do not.
- Calling the helper with another transaction, a shadowed binding, an optional
  call (`finalize?.(tx)`), or a spread argument at or before
  `transactionArgument` leaves the held transaction open.
- Calling the helper on only one branch, or inside a loop (`while`, `for`,
  `for-in`, `for-of`, `do-while`), `switch`, or labeled statement, leaves the
  hold live; a `try`/`catch`, `.catch(...)`, or two-argument
  `.then(..., onRejected)` around the helper call also keeps the transaction
  held in case the helper rejects before committing.
- Do not list a helper that commits or rolls back on only some paths: this
  single-file rule does not read the helper's file, so listing a helper
  declares that every returning path ends that transaction.
- Applies to transaction handles from `transactionFactories` and
  `transactionHelpers` callbacks (straight-line `pool.connect()` and
  `checkoutHelpers` checkouts already skip imported helper calls).

Default `[]`.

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

The rule follows directly awaited calls to global `fetch`, configured external
imports, methods on directly constructed external clients, and same-file helpers
called while a transaction handle or callback client is held. It skips stored
promises, loops, and imported helper bodies (it does not read other files),
apart from the ending declared by `transactionEndHelpers`. Use
[`postgres-held-client-imported-calls`](../../rules/postgres-held-client-imported-calls.md)
for cross-module helper and pool-level write analysis.

## Suppression

```ts
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  // no-mistakes-disable-next-line postgres-no-external-call-while-holding-client
  await fetch("https://example.invalid/orders/" + id);
  client.release();
}
```

```ts
// no-mistakes-disable-file postgres-no-external-call-while-holding-client
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  await fetch("https://example.invalid/orders/" + id);
  client.release();
}
```

## Related rules

- [`postgres-no-pool-query-while-holding-client`](postgres-no-pool-query-while-holding-client.md)
  rejects `pool.query` and `pool.connect` while a client from that pool is held.
- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  `BEGIN`, `COMMIT`, and `ROLLBACK` in one helper.
