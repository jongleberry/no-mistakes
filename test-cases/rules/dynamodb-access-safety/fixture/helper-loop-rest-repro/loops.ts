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

// 1. Capped loop reusing the response variable and returning its remaining key
export async function cappedReuseResponseReturnKey() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page(r.LastEvaluatedKey);
    all.push(...(r.Items ?? []));
  }
  return { all, next: r.LastEvaluatedKey };
}

// Losing twins for (1)
export async function cappedReuseResponseDropKeyTwin() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page(r.LastEvaluatedKey);
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function cappedReuseResponseNoArgTwin() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page();
    all.push(...(r.Items ?? []));
  }
  return { all, next: r.LastEvaluatedKey };
}

export async function cappedReuseResponseStaleKeyTwin() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    const next = await page(r.LastEvaluatedKey);
    all.push(...(next.Items ?? []));
  }
  return { all, next: r.LastEvaluatedKey };
}

// 2. Whole-response tests that cannot hand the object to other code
export async function wholeResponseWhileAnd() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r && r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey);
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function wholeResponseIfNotBreakAndTernary() {
  const all = [];
  let r: Awaited<ReturnType<typeof page>> | undefined;
  do {
    r = await page(r ? r.LastEvaluatedKey : undefined);
    if (!r) break;
    all.push(...(r.Items ?? []));
  } while (r && r.LastEvaluatedKey);
  return all;
}

// Losing twin for (2): passing the whole response to another function escapes
export async function wholeResponseEscapedToFnTwin(handle: (res: unknown) => void) {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r && r.LastEvaluatedKey) {
    handle(r);
    r = await page(r.LastEvaluatedKey);
    all.push(...(r.Items ?? []));
  }
  return all;
}

// 3. Early return of a matched item
export async function findItemForOfReturn(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    for (const i of r.Items ?? []) {
      if (i.id === id) return i;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findItemArrayFindReturn(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return hit;
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

// Losing twins for (3)
export async function earlyReturnPartialListTwin() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    if (all.length >= 5) return all;
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function earlyBreakPartialListTwin() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    if (all.length >= 5) break;
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function earlyReturnCountTwin() {
  let count = 0;
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    count += (r.Items ?? []).length;
    if (count >= 5) return count;
    key = r.LastEvaluatedKey;
  } while (key);
  return count;
}

export async function earlyReturnFlagTwin(id: string) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    all.push(...(r.Items ?? []));
    if (all.some((i) => i.id === id)) return true;
    key = r.LastEvaluatedKey;
  } while (key);
  return false;
}

export async function findItemKeyNotPassedTwin(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page();
    for (const i of r.Items ?? []) {
      if (i.id === id) return i;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findItemStaleKeyTwin(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key);
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return hit;
  } while (key);
  return undefined;
}
