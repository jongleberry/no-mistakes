# `no-mistakes/postgres-no-external-call-while-holding-client`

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
