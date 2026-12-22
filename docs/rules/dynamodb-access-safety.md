# `dynamodb-access-safety`

Detects unsafe, unbounded, or schema-invalid DynamoDB SDK access patterns in
Rust, Go, C#, Swift, Python and TypeScript without making live AWS calls.

C# and Swift reads share these checks. A local AmazonDynamoDBClient calling ScanAsync or a DynamoDBClient calling scan reads across partitions. A Query with a partition-key equality and a limit avoids that scan. Async page loops with early exits do not prove complete traversal.

Go SDK v2 reads use the same table and index checks. A direct scan on a
local SDK client is evidence. A method called `Scan` on an unrelated client
is insufficient. An untraced receiver or input can make a read,
write, batch or transaction unanalyzable. For example, passing a prebuilt
request to a DynamoDB client's `PutItem` hides the table and item. A local
cache's `PutItem` method alone gives no evidence of a DynamoDB write.

Python `boto3` low-level clients, sessions, paginators, and `Table` resources
use the same table, index, key-condition, tenant/TTL, batch, transaction, and
pagination checks. Proven `Key("...")` expressions are evaluated against the
configured schema. Dynamic `**kwargs` calls, dynamic `get_paginator` names, and
untraced receivers using DynamoDB keyword arguments are reported as unanalyzable.

Go SDK v2 writes, batches and transactions use inline request literals.
Both Go and Python distinguish resending an entire batch from passing only
`UnprocessedKeys` (get) or `UnprocessedItems` (write) into the next request.
For example, a counted loop that replaces the request with the returned subset
and sleeps before retrying avoids the warning. A branch that can continue
before the delay prevents that proof.

Returning a batch response after an error guard or exiting on a nonempty
unprocessed subset also accounts for the response. An unused result is a
discard. Passing the result to an opaque helper leaves its handling unproven.
A limit supplied at runtime can be valid even when the checker cannot prove
its value. Indexed chunks can differ between iterations.

Go transaction comparisons retain the types of literal string, number,
Boolean and readable binary values. A string `"1"` and a number `1` identify
different targets.

## Why and when

Unbounded scans, unconstrained queries, dropped continuation tokens, discarded
unprocessed batch items, and non-unique transaction items cause latency spikes,
silent data loss, throttling, and runaway read costs in production. Enable this
opt-in rule on services and workers that use `@aws-sdk/client-dynamodb`,
`@aws-sdk/lib-dynamodb`, or `aws-sdk-dynamodb`.

## What it catches

- Application `Scan` and scan paginator calls outside configured `allowScans` exceptions.
- Unbounded paginator collections and cursor loops without an iteration cap or `Limit`.
- `LastEvaluatedKey` dropped on multi-item `Query`/`Scan` reads that omit an explicit single-page `Limit: 1` contract.
- `ConsistentRead: true` on a Global Secondary Index, undeclared index names, and invalid `KeyConditionExpression` attributes when `schemaPath` or inline `schema` is provided.
- Duplicate `(TableName, Key)` targets inside one `TransactWriteItems` or `TransactGetItems` call, and statically provable batches exceeding DynamoDB limits (`BatchGetItem` > 100, `BatchWriteItem` > 25, `Transact*` > 100).
- Discarded `UnprocessedKeys`/`UnprocessedItems`, full-batch retries, and unbounded retry loops.
- Missing configured `tenantKey` or `ttl` attributes on statically resolved items/keys.
- Optional advisories (or errors under `warnings: report`) for per-row reads in loops, post-read `.filter()` / `FilterExpression` without a sort-key narrowing condition, immediate retries without backoff, and constant hot partition keys.

On TypeScript reads, inspecting or logging a continuation key still leaves
the items unpaginated. A returned continuation key or a cursor carried into
the next request provides evidence that the result can be continued.

A recognized command alone cannot establish a DynamoDB operation. For example,
`logger.send(new ScanCommand(input))` produces an unresolved diagnostic, while
the same call on a DynamoDB client still counts as a scan. Local re-exports
and factories can hide SDK bindings. The rule reports recognizable sends it
cannot trace, including Rust builder chains with an unknown receiver.

A dynamic table, item, key, index or query condition can prevent a configured
tenant, TTL or schema check. The rule identifies the missing evidence so that
an unchecked request is distinguishable from one that passed. A known table
outside the configured policy stays outside that check.

## Valid example

```ts
import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function getLatestOrder(pk: string) {
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      Limit: 1,
    }),
  );
  return res.Items?.[0] ?? null;
}
```

## Counterexample

```ts
import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function listAllOrders() {
  return client.send(new ScanCommand({ TableName: "orders" }));
}
```

Configuration, schema options, allow entries, fix steps, and suppression syntax live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/dynamodb-access-safety.md).
