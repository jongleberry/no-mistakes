import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function waitsAfterSkip(queue, skip) {
  for (let attempt = 0; attempt < 3; attempt++) {
    if (skip(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}

export async function bypassesDelay(queue, skip, bypass) {
  for (let attempt = 0; attempt < 3; attempt++) {
    if (skip(attempt)) continue;
    if (!bypass) await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}

export function configure(delay) {
  return delay;
}

export async function shadowedTimer(queue, skip, delay) {
  for (let attempt = 0; attempt < 3; attempt++) {
    if (skip(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}

export async function logsAttempt(queue, skip, reportAttempt) {
  for (let attempt = 0; attempt < 3; attempt++) {
    if (skip(attempt)) continue;
    try {
      await delay(10);
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = result.UnprocessedItems;
    } finally {
      reportAttempt(attempt);
    }
  }
}

export async function restoresInCleanup(queue, original, skip) {
  for (let attempt = 0; attempt < 3; attempt++) {
    if (skip(attempt)) continue;
    try {
      await delay(10);
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = result.UnprocessedItems;
    } finally {
      queue = original;
    }
  }
}

export async function catchesFailure(queue, skip, recover) {
  for (let attempt = 0; attempt < 3; attempt++) {
    if (skip(attempt)) continue;
    try {
      await delay(10);
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = result.UnprocessedItems;
    } catch (error) {
      queue = recover(error);
    }
  }
}

export async function aliasesRestore(queue, original, skip, restore) {
  for (let attempt = 0; attempt < 3; attempt++) {
    if (skip(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    let leftovers = result.UnprocessedItems;
    if (restore) leftovers = original;
    const next = leftovers;
    queue = next;
  }
}

export async function resetsRequestInForUpdate(queue, original, skip) {
  for (let attempt = 0; attempt++ < 3; queue = original) {
    if (skip(attempt)) continue;
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
    if (queue) continue;
    break;
  }
}

export async function clearsLocalFlag(queue, reportFirst) {
  for (let attempt = 0, first = true; attempt++ < 3; first = false) {
    if (first) reportFirst();
    await delay(10);
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
  }
}
