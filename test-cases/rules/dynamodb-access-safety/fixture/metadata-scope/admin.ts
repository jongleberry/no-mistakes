import { DynamoDBClient, DescribeTableCommand as Command, ScanCommand } from "@aws-sdk/client-dynamodb";
import * as db from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
function run(Command: typeof ScanCommand) {
  const request = new Command({ TableName: "orders" });
  return client.send(request);
}
run(ScanCommand);
function nested(db: { ListTablesCommand: typeof ScanCommand }) {
  return client.send(new db.ListTablesCommand({ TableName: "customers" }));
}
nested({ ListTablesCommand: ScanCommand });
const scan = new ScanCommand({ TableName: "orders" });
const request = scan;
scan.input.TableName = "customers";
client.send(request);
client.send(new ScanCommand({ TableName: "orders" }));
const description = new Command({ TableName: "orders" });
client.send(description);
