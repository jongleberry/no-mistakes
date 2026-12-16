import { DynamoDBClient, ScanCommand, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const input = { TableName: "orders" };

export async function coalesce(maybe) {
  let cmd = new ScanCommand(input);
  do {} while (maybe ?? (cmd = new QueryCommand(input), false));
  await client.send(cmd);
}

export async function ternary(maybe) {
  let cmd = new ScanCommand(input);
  do {} while (maybe ? (cmd = new QueryCommand(input), false) : false);
  await client.send(cmd);
}

export async function executed(maybe) {
  let cmd = new ScanCommand(input);
  do {} while (null ?? (cmd = new QueryCommand(input), false));
  await client.send(cmd);
}

export async function chosen(maybe) {
  let cmd = new ScanCommand(input);
  do {} while (true ? (cmd = new QueryCommand(input), false) : false);
  await client.send(cmd);
}

export async function skipped() {
  let cmd = new ScanCommand(input);
  do { continue; } while (false ?? (cmd = new QueryCommand(input), false));
  await client.send(cmd);
}

export async function guarded(flag) {
  let cmd = new ScanCommand(input);
  do {} while (flag && (flag || (cmd = new QueryCommand(input), false)));
  await client.send(cmd);
}
