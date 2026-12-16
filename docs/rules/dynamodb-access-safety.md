# `dynamodb-access-safety`

Detects unsafe, unbounded, or schema-invalid DynamoDB SDK access patterns in
Rust and TypeScript without making live AWS calls.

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

A dynamic table, key condition, index or item can hide a schema or tenant violation. The rule reports uncertainty when a configured constraint depends on that input. An untraceable command sent by a known DynamoDB client also produces an unanalyzable diagnostic.

Pagination and retry limits belong to the loop that performs the operation. A separate loop, a reset counter or a slice cannot bound a paginator. A Rust paginator capped with `send().take(2)` is bounded. Reading the continuation token on one response cannot justify dropping it on a second response. A returned response can carry the cursor through an object spread, but deleting or replacing the cursor loses that evidence. TypeScript for-in loops count as repeated access.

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
