import { DynamoDBClient, QueryCommand, BatchWriteItemCommand, PutItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function send(input, queue, cursor) {
  let attempts = 0;
  while (attempts < 3) {
    await client.send(new PutItemCommand(input));
  }
  retry: while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    if (++attempts >= 3) {
      if (hasItems(queue)) continue retry;
      break retry;
    }
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
    if (hasItems(queue)) continue;
    queue = undefined;
    break;
  }
  pages: while (true) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    for (const row of page.Items) {
      if (more(row)) {
        cursor = page.LastEvaluatedKey;
        continue pages;
      }
    }
    break;
  }
}
