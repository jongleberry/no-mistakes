import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function retries(queue, original, restart, canRetry) {
  let attempts = 0;
  retry: while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
    attempts++;
    if (attempts >= 3) break retry;
    if (restart) { attempts = 0; if (canRetry) continue retry; break retry; }
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (const reset of [restart, canRetry]) {
      if (reset) { queue = original; break; }
    }
    await pause(10);
  }
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (restart) {
      queue = reply.UnprocessedItems;
      if (!queue) break;
      queue = original;
      if (canRetry) continue;
      break;
    }
    queue = normalize(reply.UnprocessedItems);
  }
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    break;
  }
  return queue;
}
