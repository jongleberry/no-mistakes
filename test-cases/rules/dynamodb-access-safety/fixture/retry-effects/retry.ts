import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function cleanup(queue, pause) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    try {
      if (pause) continue;
    } finally {
      await delay(10);
    }
  }
}

export async function optional(queue, pause) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    try {
      if (pause) continue;
    } finally {
      if (pause) await delay(10);
    }
  }
}

export async function rebuilt(queue, pause) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    await delay(10);
    if (pause) {
      queue = rebuild(reply.UnprocessedItems);
      continue;
    }
    queue = reply.UnprocessedItems;
  }
}

export async function unchanged(queue, pause) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    await delay(10);
    if (pause) {
      continue;
    }
    queue = reply.UnprocessedItems;
  }
}

export async function direct(queue, pause) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    await delay(10);
    if (pause) {
      queue = reply.UnprocessedItems;
      continue;
    }
    queue = reply.UnprocessedItems;
  }
}

export async function rebuiltObject(queue, pause) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (pause) {
      queue = { orders: reply.UnprocessedItems.orders };
      continue;
    }
    queue = reply.UnprocessedItems;
  }
}

export async function bypass(queue, skip) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    if (skip) continue;
    try {
      report(attempt);
    } finally {
      await delay(10);
    }
  }
}

export async function skippedAssignment(queue, pause, orders) {
  for (let attempt = 0; attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (pause) {
      queue ||= { orders };
      continue;
    }
    queue = reply.UnprocessedItems;
  }
}
