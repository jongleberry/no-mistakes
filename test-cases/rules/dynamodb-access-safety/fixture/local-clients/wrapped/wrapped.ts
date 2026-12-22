import { GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

declare const wrappedDynamo: { send(cmd: unknown): unknown };

const makeWrapped = () => wrappedDynamo;
const pool = new Map([["east", wrappedDynamo]]);
const clients = { east: wrappedDynamo };

makeWrapped().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
const db = pool.get("east");
if (db) db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
pool.get("east")?.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
clients.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));

// Failing scan twin and unguarded lookup twin
makeWrapped().send(new ScanCommand({ TableName: "Books" }));
pool.get("east").send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
