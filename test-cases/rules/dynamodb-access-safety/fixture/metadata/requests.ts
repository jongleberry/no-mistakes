import { DynamoDBClient, DescribeTableCommand as Describe, ListTablesCommand, ScanCommand } from "@aws-sdk/client-dynamodb";
import * as db from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const describe = new Describe({ TableName: "orders" });
client.send(describe);
const list = new ListTablesCommand({});
client.send(list);
client.send(new ListTablesCommand({}));
const alias = describe;
client.send(alias);
const backups = new db.ListBackupsCommand({});
client.send(backups);
client.send(new db.DescribeTimeToLiveCommand({ TableName: "orders" }));
let changing: Describe | ScanCommand = describe;
changing = new ScanCommand({ TableName: "orders" });
client.send(changing);
export function dynamic(request: ScanCommand) {
  return client.send(request);
}
