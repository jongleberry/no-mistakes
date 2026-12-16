import { DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const input = { TableName: "orders", KeyConditionExpression: "pk = :p" };

export async function loops(hasMore: () => boolean) {
  let skipped = new ScanCommand({ TableName: "orders" });
  do {} while (hasMore() && (skipped = new QueryCommand(input)));
  await client.send(skipped);

  let definite = new ScanCommand({ TableName: "orders" });
  do {} while (true && (definite = new QueryCommand(input), false));
  await client.send(definite);

  let replaced = new ScanCommand({ TableName: "orders" });
  do { replaced = new QueryCommand(input); } while (hasMore() && false);
  await client.send(replaced);
}

export async function optional(first: boolean, clear: boolean) {
  let cmd = new ScanCommand({ TableName: "orders" });
  if (first) cmd = new ScanCommand({ TableName: "sandbox" });
  if (clear) cmd = undefined;
  cmd ??= new QueryCommand(input);
  await client.send(cmd);

  let reverse = new ScanCommand({ TableName: "sandbox" });
  if (first) reverse = new ScanCommand({ TableName: "orders" });
  if (clear) reverse = undefined;
  reverse ??= new QueryCommand(input);
  await client.send(reverse);

  let allowed = new ScanCommand({ TableName: "sandbox" });
  if (clear) allowed = undefined;
  allowed ??= new QueryCommand(input);
  await client.send(allowed);
}

export async function control(hasMore: () => boolean) {
  let query = new QueryCommand(input);
  do {} while (false && (query = new ScanCommand({ TableName: "orders" })));
  await client.send(query);

  let prior = new ScanCommand({ TableName: "orders" });
  do {} while (!hasMore() || (prior = new QueryCommand(input), false));
  await client.send(prior);
}

export async function sequence(hasMore: () => boolean) {
  let cmd = new ScanCommand({ TableName: "orders" });
  do {} while ((hasMore() && (cmd = new QueryCommand(input)), false));
  await client.send(cmd);
}
