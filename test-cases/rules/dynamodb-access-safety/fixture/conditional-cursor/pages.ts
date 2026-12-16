import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({
  TableName: "orders",
  KeyConditionExpression: "pk = :pk",
  ExpressionAttributeValues: { ":pk": { S: "order-1" } },
});

export async function conditional(flag: boolean) {
  const page = await client.send(query);
  page.LastEvaluatedKey = flag && page.LastEvaluatedKey;
  return page.Items;
}

export async function normalized() {
  const page = await client.send(query);
  page.LastEvaluatedKey = normalizeKey(page.LastEvaluatedKey);
  return page.Items;
}

export async function eitherArm(flag: boolean) {
  const page = await client.send(query);
  page.LastEvaluatedKey = flag ? page.LastEvaluatedKey : undefined;
  return page.Items;
}

export async function bothArms(flag: boolean) {
  const page = await client.send(query);
  page.LastEvaluatedKey = flag ? normalizeKey(page.LastEvaluatedKey) : page.LastEvaluatedKey;
  return page.Items;
}

export async function alwaysReads() {
  const page = await client.send(query);
  page.LastEvaluatedKey = true && normalizeKey(page.LastEvaluatedKey);
  return page.Items;
}

export async function neverReads() {
  const page = await client.send(query);
  page.LastEvaluatedKey = null && page.LastEvaluatedKey;
  return page.Items;
}
