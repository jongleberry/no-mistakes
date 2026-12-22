import { DynamoDBClient, ScanCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
client.send(new ScanCommand({ TableName: "bins" }));
