import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";

const client = new DynamoDBClient({});

export function unrelated(pause, Promise, setTimeout) {
  return [pause, Promise, setTimeout];
}

export async function retry(queue, localDelay) {
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const pause = localDelay;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await new Promise(resolve => setTimeout(resolve, 10));
  }
  for (let n = 0; n < 3; n++) {
    const setTimeout = localDelay;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await new Promise(resolve => setTimeout(resolve, 10));
  }
}

export async function shadowed(queue, pause, Promise) {
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await new Promise(resolve => setTimeout(resolve, 10));
  }
}
