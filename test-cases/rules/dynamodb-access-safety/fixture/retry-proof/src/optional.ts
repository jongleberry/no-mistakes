import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function batches(queue) {
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const row of [0]) { if (skip()) break; queue = reply.UnprocessedItems; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const row of [0]) { if (useSubset()) queue = reply.UnprocessedItems; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const row of [0]) { queue = reply.UnprocessedItems; }
    await pause(10);
  }
}
