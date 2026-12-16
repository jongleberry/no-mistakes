import { DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function choose(flag: boolean) {
  let cmd = new QueryCommand({ TableName: "orders", IndexName: "missingA" });
  if (flag) cmd = new QueryCommand({ TableName: "orders", IndexName: "missingB" });
  await client.send(cmd);

  let replaced = new ScanCommand({ TableName: "orders" });
  do {
    replaced = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
  } while (false);
  await client.send(replaced);

  let retained = new ScanCommand({ TableName: "orders" });
  while (flag) {
    retained = new QueryCommand({ TableName: "orders" });
  }
  await client.send(retained);
}

export async function exits(flag: boolean) {
  let next = new ScanCommand({ TableName: "orders" });
  do {
    next = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
    if (flag) continue;
    break;
  } while (false);
  await client.send(next);

  let early = new ScanCommand({ TableName: "orders" });
  do {
    if (flag) break;
    early = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
  } while (false);
  await client.send(early);
}

export async function testExit(flag: boolean) {
  let cmd = new ScanCommand({ TableName: "orders" });
  do {
    if (flag) continue;
    cmd = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
  } while ((cmd = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" })), flag);
  await client.send(cmd);
}
