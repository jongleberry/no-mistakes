import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";
export function makeClient() { return new DynamoDBClient({}); }
export function makeCommand() { return new ScanCommand({ TableName: "orders" }); }
export default function client() { return new DynamoDBClient({}); }
export const command = () => { return new ScanCommand({ TableName: "orders" }); };
