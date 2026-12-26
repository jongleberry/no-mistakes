import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";
export function makeClient() { return new DynamoDBClient({}); }
export function makeCommand() { return new ScanCommand({ TableName: "orders" }); }
