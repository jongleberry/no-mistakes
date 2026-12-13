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

## Limits

The rule follows directly awaited calls in a single statement list, including
calls to a configured external import, methods on its directly constructed
clients, and global `fetch`. It skips stored promises, helper bodies called
from the checkout, and callbacks passed to transaction helpers. Use
[`postgres-held-client-imported-calls`](../rules/postgres-held-client-imported-calls.md)
for control flow and helper analysis.

## Related rules

- [`postgres-no-pool-query-while-holding-client`](postgres-no-pool-query-while-holding-client.md)
  rejects `pool.query` and `pool.connect` while a client from that pool is held.
- [`postgres-no-manual-transaction`](postgres-no-manual-transaction.md) keeps
  `BEGIN`, `COMMIT`, and `ROLLBACK` in one helper.

[Rule reference](../../plugins/no-mistakes/skills/no-mistakes/references/docs/eslint-rules/postgres-no-external-call-while-holding-client.md)
