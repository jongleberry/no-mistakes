import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function keys(record) {
  for (const k in record) {
    await client.send(new GetItemCommand({ TableName: "other", Key: record[k] }));
  }
}
