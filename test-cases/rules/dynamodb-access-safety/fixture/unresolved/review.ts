import { DynamoDBClient as Client, DescribeTableCommand as Describe, GetItemCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

export function inspect(client: Client, opts: object) {
  client.send(new ScanCommand({ TableName: "orders" }));
  client.send(new Describe({ TableName: "orders" }));
  client.send(new GetItemCommand({ ...opts, TableName: "orders", Key: { tenantId: { S: "a" } } }));
}

const direct = new Client({});
direct.send(new Describe({ TableName: "orders" }));
export function get(opts: object) {
  direct.send(new GetItemCommand({ ...opts, TableName: "orders", Key: { tenantId: { S: "a" } } }));
}
