import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const shared = { TableName: "orders", IndexName: "by-customer" };
export async function readsItem(flag: boolean) {
  await client.send(
    new GetItemCommand({ ...shared, Key: { pk: { S: "order-1" } }, ConsistentRead: flag }),
  );
}
