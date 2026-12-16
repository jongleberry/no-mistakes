import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function returnsWhenEmpty(queue) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (!reply.UnprocessedItems) return;
    queue = reply.UnprocessedItems;
    await delay(10);
  }
  return queue;
}

export async function returnsWhenPending(queue) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (reply.UnprocessedItems) return;
    queue = reply.UnprocessedItems;
    await delay(10);
  }
  return queue;
}

export async function guardedAssignmentWithUpdate(queue) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    if (paused(attempt)) continue;
    await delay(10);
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = reply.UnprocessedItems;
    queue && (queue = leftovers);
  }
}

export async function optionalAssignmentWithUpdate(queue) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    if (paused(attempt)) continue;
    await delay(10);
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = reply.UnprocessedItems;
    retain() && (queue = leftovers);
  }
}

export async function checksWrongSubset(queue) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (!reply.UnprocessedKeys) return;
    queue = reply.UnprocessedItems;
    await delay(10);
  }
  return queue;
}

export async function guardedAssignmentWithNamedLimit(queue) {
  const max = 3;
  for (let attempt = 0; queue && attempt < max; attempt++) {
    if (paused(attempt)) continue;
    await delay(10);
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = reply.UnprocessedItems;
    queue && (queue = leftovers);
  }
}
