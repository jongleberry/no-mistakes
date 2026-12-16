import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
try {
  if (failed) throw new Error();
} finally {
  await client.send(new GetItemCommand({ TableName: "orders", Key: { pk: { S: "1" } } }));
}
