import { DynamoDBClient, QueryCommand, BatchWriteItemCommand, paginateQuery } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
import { setTimeout as sleep } from "node:timers/promises";
export async function pages() {
  for await (const page of paginateQuery({ client }, { TableName: "orders", KeyConditionExpression: "pk = :pk" })) {
    for (let i = 0; i < 2; i++) consume(page, i);
  }
  let pages = 0;
  for await (const page of paginateQuery({ client }, { TableName: "orders", KeyConditionExpression: "pk = :pk" })) {
    consume(page);
    if (++pages >= 3) break;
  }
}

export async function queries() {
  const first = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  consume(first.Items, first.LastEvaluatedKey);
  const second = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  return second.Items;
}

export async function batches(queue, original) {
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (let i = 0; i < 3; i++) consume(i);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await sleep(10);
  }
  while (original) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: original }));
    consume(reply.UnprocessedItems);
  }
}

export async function separateBatches(a, b) {
  const first = await client.send(new BatchWriteItemCommand({ RequestItems: a }));
  consume(first.UnprocessedItems);
  await client.send(new BatchWriteItemCommand({ RequestItems: b }));
}

export async function cursorPages(cursor) {
  do {
    const cmd = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor });
    const page = await client.send(cmd);
    cursor = page.LastEvaluatedKey;
  } while (cursor);
}

export async function assigned() {
  let result;
  result = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  consume(result.Items);
  result = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  consume(result.Items, result.LastEvaluatedKey);
  const { Items: rows } = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  const { Items, LastEvaluatedKey } = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  return { rows, Items, LastEvaluatedKey };
}

export async function transformed(queue) {
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = transform(reply.UnprocessedItems);
  }
}

export async function independent(queue, keys) {
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = (reply as BatchWriteItemCommandOutput).UnprocessedItems;
  }
  for (const key of keys) {
    const cmd = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: key, Limit: 1 });
    const page = await client.send(cmd);
    consume(page.Items, page.LastEvaluatedKey);
  }
}

export async function copiedTokens(cursor, checkpoint) {
  do {
    const { LastEvaluatedKey: next } = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = next;
  } while (cursor);
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    checkpoint = page.LastEvaluatedKey;
  } while (cursor);
}
