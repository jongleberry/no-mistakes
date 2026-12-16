import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
export function query(names: Record<string, string>) {
  client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "#key = :v", ExpressionAttributeNames: names }));
  client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "#key = :v", ExpressionAttributeNames: { ...names, "#key": "pk" } }));
  client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :v", ExpressionAttributeNames: names }));
}
