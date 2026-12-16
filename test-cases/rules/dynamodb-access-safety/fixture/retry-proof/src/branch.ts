import { DynamoDBClient, QueryCommand, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
export async function batches(queue, cursor) {
  const original = queue;
  while (hasItems(queue)) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const row of [0]) {
      queue = reply.UnprocessedItems;
      if (needsReview(row)) { break; }
    }
  }
  while (hasItems(queue)) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (!hasItems(reply.UnprocessedItems)) break;
    for (const row of [0]) {
      queue = original;
      if (shouldRetry()) { break; } else { return; }
    }
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    for (const row of [0]) {
      if (done(row)) { cursor = page.LastEvaluatedKey; await saveCheckpoint(cursor); }
      else { break; }
      cursor = undefined;
    }
  }
}
