import { DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk OR sk = :sk" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk AND sk <> :sk" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk AND sk BETWEEN :a AND :b OR sk = :sk" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk AND begins_with(sk, :s, :extra)" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "wrong = :pk" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk AND sk BETWEEN :a AND :b" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :OR AND begins_with(sk, :s)" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk AND sk <= :high" }));

export async function unknown(condition: string) {
  await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: condition }));
}
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "(pk = :p) AND (sk >= :v)" }));
await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: ":p = pk AND :limit > sk" }));
