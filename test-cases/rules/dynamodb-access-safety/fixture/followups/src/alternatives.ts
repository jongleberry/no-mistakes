import { DynamoDBClient, QueryCommand, ScanCommand, GetItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function alternatives(flag) {
  let cmd = new QueryCommand({ TableName: "other" });
  try {
    if (flag) throw new Error();
    cmd = new ScanCommand({ TableName: "other" });
  } finally {
    await client.send(cmd);
  }
}
async function sameLine() {
  const cmd = new GetItemCommand({ TableName: "other" });
  await client.send(cmd); await client.send(cmd);
}
