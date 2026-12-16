import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";

const client = new DynamoDBClient({});

export async function clearsRequest(queue) {
  for (let attempt = 0; queue && attempt++ < 3; queue = null) {
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}

export async function restoresRequest(original) {
  for (let queue = original, attempt = 0; queue && attempt++ < 3; queue = original) {
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}

export async function replacesRequest(queue, replace) {
  for (let attempt = 0; queue && attempt++ < 3; queue = replace()) {
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}

export async function oneAttempt(original) {
  for (let queue = original, attempt = 0; queue && attempt++ < 1; queue = original) {
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}

export async function clearsOnContinue(queue) {
  for (let attempt = 0; queue && attempt++ < 3; queue = false) {
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
    continue;
  }
}

export async function returnsLeftovers(queue) {
  for (let active = true; active; active = false) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    return result.UnprocessedItems;
  }
}

export async function guarded(queue, paused) {
  for (let attempt = 0; queue && attempt++ < 3;) {
    if (paused(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue && (queue = result.UnprocessedItems);
  }
}

export async function omitsLeftovers(queue, paused, retain) {
  for (let attempt = 0; queue && attempt++ < 3;) {
    if (paused(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = result.UnprocessedItems;
    if (retain()) queue = leftovers;
  }
}
