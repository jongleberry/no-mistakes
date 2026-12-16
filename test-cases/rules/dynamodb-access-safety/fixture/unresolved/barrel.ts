import { DynamoDBClient, ScanCommand as Scan, makeClient } from "./local";

const local = new DynamoDBClient({});
local.send(new Scan({ TableName: "orders" }));
makeClient().send(new Scan({ TableName: "orders" }));
const command = new Scan({ TableName: "orders" });
local.send(command);
