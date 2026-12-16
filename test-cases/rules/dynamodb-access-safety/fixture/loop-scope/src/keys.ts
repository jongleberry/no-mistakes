import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function readKeys(keys) {
  for (const k in keys) {
    await client.send(new GetItemCommand({ TableName: "orders", Key: { pk: { S: k } } }));
  }
  for (const k in keys) {
    // The caller will retry failed reads.
    await client.send(new GetItemCommand({ TableName: "orders", Key: { pk: { S: k } } }));
  }
  await client.send(new GetItemCommand({ TableName: "orders", Key: { pk: { S: "outside" } } }));
}
