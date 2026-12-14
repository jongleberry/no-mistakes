import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function exportOrdersAdmin(cursor?: Record<string, unknown>) {
  const res = await client.send(
    new ScanCommand({
      TableName: "orders",
      ExclusiveStartKey: cursor as never,
      Limit: 100,
    }),
  );
  return { items: res.Items ?? [], next: res.LastEvaluatedKey };
}
