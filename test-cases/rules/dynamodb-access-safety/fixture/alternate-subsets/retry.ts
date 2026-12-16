import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function subsets(queue, choose) {
  for (let attempt = 0; attempt < 3; attempt++) {
    await delay(10);
    if (choose(attempt)) {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = result.UnprocessedItems;
    } else {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = result.UnprocessedItems;
    }
  }
}

export async function restores(queue, original, choose, restore) {
  for (let attempt = 0; attempt < 3; attempt++) {
    await delay(10);
    if (choose(attempt)) {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = result.UnprocessedItems;
    } else {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = result.UnprocessedItems;
      if (restore) queue = original;
    }
  }
}

export async function sharedLeftovers(queue, choose) {
  for (let attempt = 0; attempt < 3; attempt++) {
    await delay(10);
    let leftovers;
    if (choose(attempt)) {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      leftovers = result.UnprocessedItems;
    } else {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      leftovers = result.UnprocessedItems;
    }
    queue = leftovers;
  }
}

export async function skipsUpdate(queue, choose) {
  let next;
  for (let attempt = 0; attempt++ < 3; queue ||= next) {
    await delay(10);
    if (choose(attempt)) {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      next = result.UnprocessedItems;
      continue;
    }
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    next = result.UnprocessedItems;
    continue;
  }
}

export async function assignsInUpdate(queue, choose) {
  let next;
  for (let attempt = 0; attempt++ < 3; queue = next) {
    await delay(10);
    if (choose(attempt)) {
      const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      next = result.UnprocessedItems;
      continue;
    }
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    next = result.UnprocessedItems;
    continue;
  }
}
