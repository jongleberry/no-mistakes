import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function firstPage(keys, cursor) {
  for (const key of keys) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    const next = page.LastEvaluatedKey;
    if (page.Items?.length) {
      cursor = next;
      return { key, items: page.Items, cursor };
    }
  }
}
