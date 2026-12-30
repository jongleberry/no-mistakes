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

export async function doWhileDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // doWhile Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function whileTrueDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // whileTrue Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function* asyncGenDirect() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // asyncGen Direct
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
  } while (key);
}

export async function whileTrueAssignFirstDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // whileTrueAssignFirst Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return all;
}

export async function whileTrueReturnDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // whileTrueReturn Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) return all;
    key = r.LastEvaluatedKey;
  }
}

export async function forEverDirect() {
  const all = [];
  for (let key: QueryCommandInput["ExclusiveStartKey"]; ; ) {
    const r = await page(key); // forEver Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function whileKeyStartDirect(start?: QueryCommandInput["ExclusiveStartKey"]) {
  const all = [];
  let key = start;
  while (key) {
    const r = await page(key); // whileKeyStart Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function destructuredDoWhileDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const { Items, LastEvaluatedKey } = await page(key); // destructuredDoWhile Direct
    all.push(...(Items ?? []));
    key = LastEvaluatedKey;
  } while (key);
  return all;
}

export async function ifElseKeyDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // ifElseKey Direct
    all.push(...(r.Items ?? []));
    if (r.LastEvaluatedKey) { key = r.LastEvaluatedKey; } else { break; }
  } while (true);
  return all;
}

export async function* asyncGenWhileTrueDirect() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // asyncGenWhileTrue Direct
    yield* r.Items ?? [];
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
}

export async function forUpdateKeyDirect() {
  const all = [];
  let next: QueryCommandInput["ExclusiveStartKey"];
  for (let key: QueryCommandInput["ExclusiveStartKey"]; ; key = next) {
    const r = await page(key); // forUpdateKey Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    next = r.LastEvaluatedKey;
  }
  return all;
}

export async function keyGuardTernaryDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key ? key : undefined); // keyGuardTernary Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function keyCoalesceArgDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key ?? undefined); // keyCoalesceArg Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function forOfItemsDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // forOfItems Direct
    for (const item of r.Items ?? []) all.push(item);
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function continueAfterAssignDirect(skip: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // continueAfterAssign Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (skip) continue;
  } while (key);
  return all;
}

export async function tryFinallyAssignDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // tryFinallyAssign Direct
    all.push(...(r.Items ?? []));
    try { key = r.LastEvaluatedKey; } finally { console.log("ok"); }
  } while (key);
  return all;
}

export async function directLoop() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await db.send(new QueryCommand({ // directLoop Direct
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

// Losing twins for all 3 accepted forms.
export async function doWhileLogOnlyDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // doWhileLogOnly Direct
    all.push(...(r.Items ?? []));
    console.log(r.LastEvaluatedKey);
  } while (key);
  return all;
}

export async function doWhileBreakFirstDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // doWhileBreakFirst Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    break;
  } while (key);
  return all;
}

export async function doWhileNeverPassedDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(); // doWhileNeverPassed Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function doWhileSomeAssignDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // doWhileSomeAssign Direct
    all.push(...(r.Items ?? []));
    if (flag) key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function doWhileSomeArgDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(flag ? key : undefined); // doWhileSomeArg Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function whileTrueLogOnlyDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // whileTrueLogOnly Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    console.log(r.LastEvaluatedKey);
  }
  return all;
}

export async function whileTrueBreakFirstDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // whileTrueBreakFirst Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    break;
  }
  return all;
}

export async function whileTrueNeverPassedDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(); // whileTrueNeverPassed Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function whileTrueSomeAssignDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // whileTrueSomeAssign Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    if (flag) key = r.LastEvaluatedKey;
  }
  return all;
}

export async function whileTrueSomeArgDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(flag ? key : undefined); // whileTrueSomeArg Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function* asyncGenLogOnlyDirect() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // asyncGenLogOnly Direct
    yield* r.Items ?? [];
    console.log(r.LastEvaluatedKey);
  } while (key);
}

export async function* asyncGenBreakFirstDirect() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // asyncGenBreakFirst Direct
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
    break;
  } while (key);
}

export async function* asyncGenNeverPassedDirect() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(); // asyncGenNeverPassed Direct
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
  } while (key);
}

export async function* asyncGenSomeAssignDirect(flag: boolean) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // asyncGenSomeAssign Direct
    yield* r.Items ?? [];
    if (flag) key = r.LastEvaluatedKey;
  } while (key);
}

export async function* asyncGenSomeArgDirect(flag: boolean) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(flag ? key : undefined); // asyncGenSomeArg Direct
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
  } while (key);
}

// Adversarial losing twins.
export async function earlyBreakDirect(early: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyBreak Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (early) break;
  } while (key);
  return all;
}

export async function continueSkipDirect(skip: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // continueSkip Direct
    all.push(...(r.Items ?? []));
    if (skip) continue;
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function preBreakDirect(early: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    if (early) break;
    const r = await page(key); // preBreak Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function clobberDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // clobber Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    key = undefined;
  } while (key);
  return all;
}

export async function guardedStopDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // guardedStop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  } while (flag);
  return all;
}

export async function capturedWriteDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  const reset = () => { key = undefined; };
  do {
    const r = await page(key); // capturedWrite Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    reset();
  } while (key);
  return all;
}

export async function deletedKeyDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // deletedKey Direct
    all.push(...(r.Items ?? []));
    delete r.LastEvaluatedKey;
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function caughtContinueDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    try {
      const r = await page(key); // caughtContinue Direct
      all.push(...(r.Items ?? []));
      key = r.LastEvaluatedKey;
    } catch {
      continue;
    }
  } while (key);
  return all;
}

export async function conditionalCallDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(flag ? undefined : key); // conditionalCall Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function itemsLengthBreakDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // itemsLengthBreak Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!r.Items?.length) break;
  } while (key);
  return all;
}
