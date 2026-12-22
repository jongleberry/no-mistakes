const { DynamoDBClient, GetItemCommand, ScanCommand } = require("@aws-sdk/client-dynamodb");
const { DynamoDBDocumentClient } = require("@aws-sdk/lib-dynamodb");

const make = () => new DynamoDBClient({});
const makeDoc = () => DynamoDBDocumentClient.from(make());
const pool = new Map([["east", new DynamoDBClient({})]]);
const clients = { east: new DynamoDBClient({}) };

make().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "1" } } }));
makeDoc().send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "2" } } }));
const db = pool.get("east");
if (db) {
  db.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "3" } } }));
}
clients.east.send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "4" } } }));

// Failing scan and unresolved unguarded lookup
make().send(new ScanCommand({ TableName: "Books" }));
pool.get("east").send(new GetItemCommand({ TableName: "Books", Key: { id: { S: "5" } } }));
