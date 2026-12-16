import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function dropsLeftovers(original) {
  for (let queue = original; queue; queue = null) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
    return;
  }
}

export async function returnsLeftovers(original) {
  for (let queue = original; queue; queue = null) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    return result.UnprocessedItems;
  }
}

export async function optionalAssignment(queue) {
  for (let attempt = 0; queue && attempt++ < 3;) {
    if (paused(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = result.UnprocessedItems;
    retain() && (queue = leftovers);
  }
}

export async function guardedAssignment(queue) {
  for (let attempt = 0; queue && attempt++ < 3;) {
    if (paused(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = result.UnprocessedItems;
    queue && (queue = leftovers);
  }
}

export async function conditionalWithoutContinue(original) {
  for (let attempt = 0, queue = original; queue && attempt++ < 3;) {
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = result.UnprocessedItems;
    retain() ? (queue = leftovers) : (queue = original);
  }
}
