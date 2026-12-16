import { DynamoDBClient, QueryCommand, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function send(queue, original, cursor, start) {
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
    if (useSubset()) continue;
    queue = original;
  }
  let attempts = 0;
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
    attempts++;
    if (attempts >= 3) { break; } else { continue; }
  }
  while (true) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    try {
      cursor = page.LastEvaluatedKey;
      if (retry()) continue;
    } finally {
      cursor = start;
    }
    break;
  }
}

export async function guards(queue, original) {
  while (queue) {
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    await pause(10);
    if (needsRetry()) {
      queue = reply.UnprocessedItems;
      continue;
    } else {
      queue = original;
      break;
    }
  }
  while (queue) {
    if (paused()) { queue = original; continue; }
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
  }
}
