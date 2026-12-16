import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";
export default function client() { return new DynamoDBClient({}); }
export function command() { return new ScanCommand({ TableName: "orders" }); }
