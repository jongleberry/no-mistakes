import { DynamoDBClient, ListTablesCommand, ScanCommand, QueryCommand, TransactGetItemsCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
export async function lookup() {
  const query = new QueryCommand({ TableName: "orders", Limit: 1, KeyConditionExpression: "pk = :p", ExpressionAttributeValues: { ":p": { S: "a" } } });
  const request = query;
  const result = await client.send(request);
  return result.Items?.[0];
}
const tx = new TransactGetItemsCommand({ TransactItems: [
  { Get: { TableName: "orders", Key: { pk: { S: "a" } } } },
  { Get: { TableName: "orders", Key: { pk: { S: "a" } } } },
] });
const transaction = tx;
client.send(transaction);
const scan = new ScanCommand({ TableName: "orders" });
let request: ListTablesCommand | ScanCommand = new ListTablesCommand({});
request ??= scan;
client.send(request);
let current: ListTablesCommand | ScanCommand = scan;
current ||= new ListTablesCommand({});
client.send(current);
