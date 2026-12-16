import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });

export async function fallbackReads(flag) {
  const page = await client.send(query);
  page.LastEvaluatedKey =
    (flag && normalizeKey(page.LastEvaluatedKey)) || page.LastEvaluatedKey;
  return page.Items;
}

export async function optionalRead(flag) {
  const page = await client.send(query);
  page.LastEvaluatedKey = flag && page.LastEvaluatedKey;
  return page.Items;
}

export async function conditionalAlias(flag) {
  const page = await client.send(query);
  const next = flag ? page.LastEvaluatedKey : undefined;
  page.LastEvaluatedKey = next;
  return page.Items;
}

export async function unconditionalAlias() {
  const page = await client.send(query);
  const next = page.LastEvaluatedKey;
  page.LastEvaluatedKey = next;
  return page.Items;
}

export async function nullishFallbackReads(flag) {
  const page = await client.send(query);
  page.LastEvaluatedKey = (flag ? normalizeKey(page.LastEvaluatedKey) : undefined)
    ?? page.LastEvaluatedKey;
  return page.Items;
}

export async function skippedRead() {
  const page = await client.send(query);
  page.LastEvaluatedKey = false && page.LastEvaluatedKey;
  return page.Items;
}

export async function fixedRead() {
  const page = await client.send(query);
  page.LastEvaluatedKey = true && page.LastEvaluatedKey;
  return page.Items;
}
