import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function pages(cursor, original) {
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    for (const row of [0]) {
      if (done()) { cursor = page.LastEvaluatedKey; break; }
      cursor = page.LastEvaluatedKey;
    }
  }
}
