import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
export async function loadOrders() {
  return client.send(new ScanCommand({ TableName: "orders" }));
}
