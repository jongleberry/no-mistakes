import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function pages(cursor, original) {
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    group: for (const g of [0]) {
      cursor = page.LastEvaluatedKey;
      for (const row of [0]) {
        cursor = original;
        if (stop()) { break group; }
      }
      break;
    }
  }
}
