import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function once(cursor) {
  pages: while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    for (const row of [0]) {
      if (done()) { cursor = undefined; break; }
      cursor = page.LastEvaluatedKey;
      break pages;
    }
  }
  return cursor;
}
