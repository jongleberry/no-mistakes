import { DynamoDBClient, GetItemCommand } from "@aws-sdk/client-dynamodb";

const make = () => new DynamoDBClient({});
const pool = new Map([["east", new DynamoDBClient({})]]);

make().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
const db = pool.get("east");
if (db) db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
