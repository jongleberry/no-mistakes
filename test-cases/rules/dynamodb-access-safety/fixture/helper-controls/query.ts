import { DynamoDB } from "@aws-sdk/client-dynamodb";
function load(client: DynamoDB) {
  return client.query({ TableName: "orders", KeyConditionExpression: "pk = :v", ExpressionAttributeValues: { ":v": { S: "a" } }, Limit: 1 });
}
load(new DynamoDB({}));
