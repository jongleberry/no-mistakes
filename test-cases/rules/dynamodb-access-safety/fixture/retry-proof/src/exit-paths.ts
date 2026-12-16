import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function retry(queue, original, cancelled) {
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (!hasItems(reply.UnprocessedItems)) { queue = undefined; break; }
  }
  let attempts = 0;
  while (queue && attempts < 3) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    attempts++;
    await pause(10);
    if (cancelled) { attempts = 0; break; }
  }
  for (let n = 0; n < 3; n++) {
    if (cancelled) { queue = undefined; break; }
    if (paused()) { await pause(10); continue; }
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (const cancel of [cancelled]) {
      if (cancel) { queue = original; return; }
    }
    await pause(10);
  }
}
