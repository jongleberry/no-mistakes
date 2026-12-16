import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";
export { DynamoDBClient, ScanCommand };
export const makeClient = () => new DynamoDBClient({});
export const makeCommand = () => new ScanCommand({ TableName: "orders" });
