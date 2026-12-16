import { DynamoDBClient, ScanCommand, QueryCommand, PutItemCommand } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient } from "@aws-sdk/lib-dynamodb";
import { makeClient, makeCommand } from "./local";

const client = new DynamoDBClient({});
const doc = DynamoDBDocumentClient.from(client);
const scan = new ScanCommand({ TableName: "orders" });
declare const logger: { send(value: unknown): void };
declare const gateway: typeof client;

logger.send(new ScanCommand({ TableName: "orders" }));
logger.send(scan);
client.send(scan);
doc.send(scan);
gateway.send(scan);
makeClient().send(scan);
client.send(makeCommand());

export function dynamic(table: string, expression: string, item: any, command: any) {
  client.send(command);
  client.send(new QueryCommand({ TableName: table, KeyConditionExpression: "pk = :p" }));
  client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: expression }));
  client.send(new PutItemCommand({ TableName: "orders", Item: item }));
  client.send(new PutItemCommand({ TableName: "sessions", Item: item }));
  client.send(new PutItemCommand({ TableName: "outside", Item: item }));
}

export function indexed(index: string) {
  new DynamoDBClient({}).send(new QueryCommand({ TableName: "orders", IndexName: index, KeyConditionExpression: "pk = :p" }));
}
