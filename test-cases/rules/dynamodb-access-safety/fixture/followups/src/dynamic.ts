import { DynamoDBClient, PutItemCommand, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function dynamic(table, item, expression, cmd) {
  await client.send(new PutItemCommand({ TableName: table, Item: { pk: "x" } }));
  await client.send(new PutItemCommand({ TableName: "orders", Item: item }));
  await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: expression }));
  await client.send(cmd);
}
