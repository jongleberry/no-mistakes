import { DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, QueryCommand, type QueryCommandInput } from "@aws-sdk/lib-dynamodb";

const db = DynamoDBDocumentClient.from(new DynamoDBClient({}));
const page = (key?: QueryCommandInput["ExclusiveStartKey"]) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    ExclusiveStartKey: key,
  }));

export async function doWhileHelper() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function whileTrueHelper() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function* asyncGenHelper() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
  } while (key);
}

export async function directLoop() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await db.send(new QueryCommand({
      TableName: "Tasks",
      KeyConditionExpression: "ownerId = :id",
      ExpressionAttributeValues: { ":id": "a" },
      ExclusiveStartKey: key,
    }));
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function logOnlyTwin() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    console.log(r.LastEvaluatedKey);
  } while (key);
  return all;
}

export async function breakFirstTwin() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    break;
  } while (key);
  return all;
}

export async function neverPassedTwin() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page();
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function someIterationsTwin(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(flag ? key : undefined);
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}
