import { DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
let command = new QueryCommand({ TableName: "orders" });
let read = new QueryCommand({ TableName: "orders" });
try {
  if (failed) {
    command = new ScanCommand({ TableName: "orders" });
    read = new QueryCommand({ TableName: "archive" });
    throw new Error();
  }
} finally {
  await client.send(command);
  await client.send(read);
  await client.send(new ScanCommand({})); await client.send(new ScanCommand({}));
}
