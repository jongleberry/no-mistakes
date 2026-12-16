import * as sdk from "@aws-sdk/client-dynamodb";
import * as local from "./local";
import { ScanCommand as LocalScan } from "./local";

const real = new sdk.DynamoDBClient({});
const stored = new LocalScan({ TableName: "orders" });
declare const logger: { send(value: unknown): void };
real.send(stored);
logger.send(new local.ScanCommand({ TableName: "orders" }));
logger.send("unrelated");
real.send(new sdk.ScanCommand({ TableName: "orders" }));
