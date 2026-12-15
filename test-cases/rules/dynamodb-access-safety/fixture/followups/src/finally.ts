import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function finish(failed) {
  try {
    if (failed) throw new Error();
  } finally {
    await client.send(new GetItemCommand({ TableName: "orders", Key: { pk: { S: "1" } } }));
  }
}
