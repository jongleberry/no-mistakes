import { DynamoDBClient, QueryCommand, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function run(queue, original, cursor, restart) {
  retry: for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
    for (const row of [0]) {
      if (restart) { queue = original; break; }
      break retry;
    }
  }
  safe: for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
    for (const row of [0]) {
      if (restart) break;
      queue = original;
      break safe;
    }
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    group: for (const g of [0]) {
      for (const row of [0]) { cursor = page.LastEvaluatedKey; break group; }
    }
  }
}
