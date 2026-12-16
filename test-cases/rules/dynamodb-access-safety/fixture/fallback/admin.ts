import { DynamoDBClient, ScanCommand, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
export async function run(clear: boolean) {
  let request: ScanCommand | undefined = new ScanCommand({ TableName: "orders" });
  if (clear) request = undefined;
  request ??= new ScanCommand({ TableName: "customers" });
  await client.send(request);
  const batch = new BatchWriteItemCommand({ RequestItems: { orders: [
    { DeleteRequest: { Key: { pk: { S: "a" } } } },
  ] } });
  const alias = batch;
  await client.send(alias);
  return client.send(alias);
}
client.send(new ScanCommand({ TableName: "orders" }));
