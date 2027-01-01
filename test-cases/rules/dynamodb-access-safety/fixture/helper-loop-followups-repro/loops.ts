import { DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, QueryCommand, type QueryCommandInput } from "@aws-sdk/lib-dynamodb";

const db = DynamoDBDocumentClient.from(new DynamoDBClient({}));
type Options = { size: number; key?: QueryCommandInput["ExclusiveStartKey"] };
const page = (key?: QueryCommandInput["ExclusiveStartKey"]) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    ExclusiveStartKey: key,
  }));
const byOptions = ({ size, key }: Options) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    Limit: size,
    ExclusiveStartKey: key,
  }));

// 3 accepted forms from #11132
export async function reuseResponseVarWhile() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey);
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function cappedForReturnKey() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return { all, next: key };
}

export async function stateObjectPropDoWhile() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await page(st.key);
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

// 3 losing twins from #11132 (must stay dropped-continuation-token)
export async function reuseResponseVarNoArgTwin() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey) {
    r = await page();
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function cappedForDropKeyTwin() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return all;
}

export async function stateObjectPropNeverPassedTwin() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await page();
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

// 3 ordinary paging loops
export async function cappedWhileReturnEncodedKey(start?: QueryCommandInput["ExclusiveStartKey"]) {
  const all = [];
  let key = start;
  let pages = 0;
  while (pages < 5 && key) {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    pages++;
  }
  return { all, next: key ? JSON.stringify(key) : undefined };
}

export async function reuseResponseDoWhileOptional() {
  const all = [];
  let r: Awaited<ReturnType<typeof page>> | undefined;
  do {
    r = await page(r?.LastEvaluatedKey);
    all.push(...(r.Items ?? []));
  } while (r.LastEvaluatedKey);
  return all;
}

export async function stateObjectOptionsLoop(start?: QueryCommandInput["ExclusiveStartKey"]) {
  const all = [];
  const cursor: { next?: QueryCommandInput["ExclusiveStartKey"] } = { next: start };
  while (cursor.next) {
    const r = await byOptions({ size: 25, key: cursor.next });
    all.push(...(r.Items ?? []));
    cursor.next = r.LastEvaluatedKey;
  }
  return all;
}
