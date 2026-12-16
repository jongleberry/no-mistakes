import { DynamoDB, type QueryInput } from "@aws-sdk/client-dynamodb";
function withClient(fn: (client: DynamoDB) => unknown) { return fn(new DynamoDB({})); }
function load(input: QueryInput) {
  return withClient((client: DynamoDB) => client.query(input));
}
load({ TableName: "orders", KeyConditionExpression: "wrong = :v", ExpressionAttributeValues: { ":v": { S: "x" } }, Limit: 1 });
