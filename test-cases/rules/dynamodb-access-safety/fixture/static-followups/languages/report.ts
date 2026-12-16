import { DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

await client.send(new ScanCommand({ TableName: "orders" }));
