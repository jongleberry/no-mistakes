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

// Accepted cases covering switch, try/catch, branches, absent joins, destructuring,
// labeled continue, loop test logic, logical args, and inner loops.
export async function switchPassAllArmsAcceptDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    let next: QueryCommandInput["ExclusiveStartKey"];
    switch (mode) {
      case 1:
        next = key;
        break;
      case 2:
      default:
        next = key;
    }
    const r = await page(next); // switchPassAllArmsAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function tryCatchBeforeCallAcceptDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  let retries = 0;
  do {
    try {
      retries++;
    } catch {
      console.log(retries);
    }
    const r = await page(key); // tryCatchBeforeCallAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function branchAssignAcceptDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    let next: QueryCommandInput["ExclusiveStartKey"];
    if (flag) {
      next = key;
    } else {
      next = key;
    }
    const r = await page(next); // branchAssignAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function absentGuardBranchAcceptDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    let next = key;
    if (!key) {
      next = undefined;
    }
    if (key) {
      console.log("has");
    } else {
      next = undefined;
    }
    const r = await page(next); // absentGuardBranchAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function destructuredVarAcceptDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // destructuredVarAccept Direct
    const { Items, LastEvaluatedKey } = r;
    all.push(...(Items ?? []));
    key = LastEvaluatedKey;
  } while (key);
  return all;
}

export async function labeledContinueAcceptDirect(skip: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  outer: do {
    const r = await page(key); // labeledContinueAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (skip) continue outer;
  } while (key);
  return all;
}

export async function whileLogicalAcceptDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // whileLogicalAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key && (flag || key !== undefined));
  return all;
}

export async function doWhileAssignTestAcceptDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  let next: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // doWhileAssignTestAccept Direct
    all.push(...(r.Items ?? []));
    next = r.LastEvaluatedKey;
  } while ((key = next));
  return all;
}

export async function logicalArgAcceptDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    if (flag || Boolean(key) || undefined !== key) console.log("x");
    const r = await page(key && key); // logicalArgAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function innerLoopsAcceptDirect(
  items: number[],
  obj: Record<string, number>,
  flag: boolean,
) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    for (let i = 0; i < 1; i++) {
      if (i === 0) break;
    }
    for (const _ of items) continue;
    for (const _ in obj) {}
    while (flag) break;
    do {
      flag = false;
    } while (flag);
    const r = await page(key); // innerLoopsAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

// Losing twins covering switch, try/catch, finally, branches, destructuring,
// labeled break, for-of/for-update overwrites, and compound assignment.
export async function switchMissingArmDropDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    let next: QueryCommandInput["ExclusiveStartKey"];
    switch (mode) {
      case 1:
        next = key;
        break;
      case 2:
        break;
    }
    const r = await page(next); // switchMissingArmDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function tryCatchClobberKeyDropDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    try {
      if (flag) {
        key = undefined;
        throw new Error("x");
      }
    } catch {
      console.log("err");
    }
    const r = await page(key); // tryCatchClobberKeyDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function tryReturnFinallyDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // tryReturnFinallyDrop Direct
    all.push(...(r.Items ?? []));
    try {
      key = r.LastEvaluatedKey;
      return all;
    } finally {
      console.log("done");
    }
  } while (key);
  return all;
}

export async function branchAssignDropDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    let next: QueryCommandInput["ExclusiveStartKey"];
    if (flag) {
      next = key;
    } else {
      next = undefined;
    }
    const r = await page(next); // branchAssignDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function destructureAssignClobberDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    ([key] = [undefined]);
    const r = await page(key); // destructureAssignClobberDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function labeledBreakDropDirect(early: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  outer: do {
    const r = await page(key); // labeledBreakDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (early) break outer;
  } while (key);
  return all;
}

export async function forOfOverwriteDropDirect(
  items: QueryCommandInput["ExclusiveStartKey"][],
) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    for (key of items) {}
    const r = await page(key); // forOfOverwriteDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function forUpdateOverwriteDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    for (let i = 0; i < 1; i++, key = undefined) {}
    const r = await page(key); // forUpdateOverwriteDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function compoundOverwriteDropDirect() {
  const all = [];
  let key: any;
  do {
    key += "";
    const r = await page(key); // compoundOverwriteDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

// Back-edge, test writes, switch test order, inner continue/labels, class fields,
// param defaults, and try/catch keys.
export async function infiniteNoBreakPartialDropDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await page(key); // infiniteNoBreakPartialDrop Direct
    all.push(...(r.Items ?? []));
    if (flag) key = r.LastEvaluatedKey;
  }
}

export async function whileTestResetDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (((key = undefined), true)) {
    const r = await page(key); // whileTestResetDrop Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function innerDoWhileTestDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // innerDoWhileTestDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    do {
      key = undefined;
    } while ((await page(key)) && false);
  } while (key);
  return all;
}

export async function switchCaseTestResetDropDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    switch (mode) {
      case ((key = undefined), 1):
        break;
      default:
        break;
    }
    const r = await page(key); // switchCaseTestResetDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function innerContinueResetDropDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    for (let i = 0; i < 2; i++) {
      if (flag) {
        key = undefined;
        continue;
      }
    }
    const r = await page(key); // innerContinueResetDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function innerLabeledContinueAcceptDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    inner: for (let i = 0; i < 2; i++) {
      if (flag) continue inner;
    }
    const r = await page(key); // innerLabeledContinueAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function innerLabeledBreakAcceptDirect(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    blk: {
      if (flag) break blk;
    }
    const r = await page(key); // innerLabeledBreakAccept Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function classFieldResetDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  class Reset {
    value = (key = undefined);
  }
  do {
    const r = await page(key); // classFieldResetDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    new Reset();
  } while (key);
  return all;
}

export async function paramDefaultCaptureDropDirect(
  key?: QueryCommandInput["ExclusiveStartKey"],
  reset = () => {
    key = undefined;
  },
) {
  const all = [];
  do {
    const r = await page(key); // paramDefaultCaptureDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    reset();
  } while (key);
  return all;
}

export async function nonLoopTryReturnCatchHandoffDirect() {
  const all = [];
  const r = await page(); // nonLoopTryReturnCatchHandoff Direct
  const key = r.LastEvaluatedKey;
  try {
    all.push(...(r.Items ?? []));
    await page(key);
    return all;
  } catch {
    await page(key);
  }
  return all;
}

export async function tryAssignedKeyLeakDropDirect(flag: boolean) {
  const all = [];
  const r = await page(); // tryAssignedKeyLeakDrop Direct
  all.push(...(r.Items ?? []));
  let key: QueryCommandInput["ExclusiveStartKey"];
  try {
    if (flag) throw new Error("x");
    key = r.LastEvaluatedKey;
  } catch {
    await page(key);
  }
  return all;
}

export async function switchLoopThrowBeforeAssignAcceptDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // switchLoopThrowBeforeAssignAccept Direct
    all.push(...(r.Items ?? []));
    switch (mode) {
      case 0:
        throw new Error("bad");
      case 1:
        break;
      default:
        break;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function switchLoopContinueAcceptDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // switchLoopContinueAccept Direct
    all.push(...(r.Items ?? []));
    switch (mode) {
      case 0:
        key = r.LastEvaluatedKey;
        continue;
      default:
        break;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function switchLoopReturnAcceptDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // switchLoopReturnAccept Direct
    all.push(...(r.Items ?? []));
    switch (mode) {
      case 0:
        await page(r.LastEvaluatedKey);
        return all;
      default:
        break;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function deleteKeyAliasDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // deleteKeyAliasDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    const alias = key;
    if (alias) delete alias.id;
  } while (key);
  return all;
}

export async function switchLoopDefaultThrowAcceptDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // switchLoopDefaultThrowAccept Direct
    all.push(...(r.Items ?? []));
    switch (mode) {
      case 0:
        break;
      default:
        throw new Error("bad");
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function switchLoopLabeledBreakAcceptDirect(mode: number) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // switchLoopLabeledBreakAccept Direct
    all.push(...(r.Items ?? []));
    sw: switch (mode) {
      case 0:
        break sw;
      default:
        throw new Error("bad");
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

// Reused response variable, capped loop returning remaining key, and local state object property.
export async function reuseResponseVarWhileDirect() {
  const all = [];
  let r = await page(); // reuseResponseVarWhilePre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey); // reuseResponseVarWhile Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function reuseResponseDoWhileOptionalDirect() {
  const all = [];
  let r: Awaited<ReturnType<typeof page>> | undefined;
  do {
    r = await page(r?.LastEvaluatedKey); // reuseResponseDoWhileOptional Direct
    all.push(...(r.Items ?? []));
  } while (r.LastEvaluatedKey);
  return all;
}

export async function cappedForReturnKeyDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await page(key); // cappedForReturnKey Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return { all, next: key };
}

export async function cappedForAssignAfterBreakReturnKeyDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await page(key); // cappedForAssignAfterBreakReturnKey Direct
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return { all, next: key };
}

export async function cappedWhileReturnEncodedKeyDirect(
  start?: QueryCommandInput["ExclusiveStartKey"],
) {
  const all = [];
  let key = start;
  let pages = 0;
  while (pages < 5 && key) {
    const r = await page(key); // cappedWhileReturnEncodedKey Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    pages++;
  }
  return { all, next: key ? JSON.stringify(key) : undefined };
}

export async function stateObjectPropDoWhileDirect() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await page(st.key); // stateObjectPropDoWhile Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

export async function stateObjectPropInitDirect(start?: QueryCommandInput["ExclusiveStartKey"]) {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: start };
  while (st.key) {
    const r = await page(st.key); // stateObjectPropInit Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  }
  return all;
}

export async function stateObjectPropCappedReturnDirect() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  for (let i = 0; i < 10; i++) {
    const r = await page(st.key); // stateObjectPropCappedReturn Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
    if (!st.key) break;
  }
  return { all, next: st.key };
}

// Losing twins for reused response variable, capped loop return, and state object property.
export async function reuseResponseVarNoArgDropDirect() {
  const all = [];
  let r = await page(); // reuseResponseVarNoArgPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey) {
    r = await page(); // reuseResponseVarNoArgDrop Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function reuseResponseVarBreakFirstDropDirect() {
  const all = [];
  let r = await page(); // reuseResponseVarBreakFirstPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey); // reuseResponseVarBreakFirstDrop Direct
    all.push(...(r.Items ?? []));
    break;
  }
  return all;
}

export async function reuseResponseVarDeleteKeyDropDirect() {
  const all = [];
  let r = await page(); // reuseResponseVarDeleteKeyPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey); // reuseResponseVarDeleteKeyDrop Direct
    all.push(...(r.Items ?? []));
    delete r.LastEvaluatedKey;
  }
  return all;
}

export async function cappedForDropKeyDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await page(key); // cappedForDropKey Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return all;
}

export async function cappedForNeverPassedDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await page(); // cappedForNeverPassedDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return { all, next: key };
}

export async function cappedForClobberBeforeReturnDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await page(key); // cappedForClobberBeforeReturnDrop Direct
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  key = undefined;
  return { all, next: key };
}

export async function stateObjectPropNeverPassedDropDirect() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await page(); // stateObjectPropNeverPassedDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

export async function stateObjectPropAliasedDropDirect() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  const alias = st;
  do {
    const r = await page(st.key); // stateObjectPropAliasedDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
    alias.key = undefined;
  } while (st.key);
  return all;
}

export async function stateObjectPropEscapedCallDropDirect() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await page(st.key); // stateObjectPropEscapedCallDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
    console.log(st);
  } while (st.key);
  return all;
}

export async function stateObjectPropParamDropDirect(st: {
  key?: QueryCommandInput["ExclusiveStartKey"];
}) {
  const all = [];
  do {
    const r = await page(st.key); // stateObjectPropParamDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

export async function stateObjectPropDeletedDropDirect() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await page(st.key); // stateObjectPropDeletedDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
    delete st.key;
  } while (st.key);
  return all;
}

export async function stateObjectPropReplayOpsAcceptDirect() {
  const all = [];
  let st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  let holder: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const fresh = { key: st.key };
    holder = { key: fresh.key };
    if (holder.key) {
      st.key = holder.key;
    }
    const r = await page(st.key); // stateObjectPropReplayOpsAccept Direct
    all.push(...(r.Items ?? []));
    st = { key: r.LastEvaluatedKey };
  } while (st.key);
  return all;
}

export async function stateObjectPropComputedWriteDropDirect(k: string, flag: boolean) {
  const all = [];
  const st: Record<string, any> = { key: undefined, nested: { key: undefined, count: 0 } };
  do {
    st[k].key = undefined;
    if (flag) st.nested.key = undefined;
    st.nested.count++;
    const r = await page(st.key); // stateObjectPropComputedWriteDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

export async function stateObjectPropObjectShapeDropDirect(
  k: string,
  extra: Record<string, unknown>,
  other: { key?: QueryCommandInput["ExclusiveStartKey"] },
  flag: boolean,
) {
  const all = [];
  let st: Record<string, any> = { key: undefined };
  let alt: Record<string, any> = { key: undefined };
  do {
    const r = await page(st.key); // stateObjectPropObjectShapeDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
    st = { ...extra, [k]: 1, reset() {}, [k + "m"]() {} };
    if (flag) alt = other;
    if (alt.key) console.log(alt.key);
    if (flag) {
      return all;
      st.key = undefined;
    }
  } while (st.key);
  return all;
}

export async function stateObjectPropCapturedWriteDropDirect() {
  const all = [];
  let st: { key?: QueryCommandInput["ExclusiveStartKey"]; nested: { a: number } } = {
    key: undefined,
    nested: { a: 0 },
  };
  const clear = () => {
    st.nested.a = 1;
    st = { key: undefined, nested: { a: 0 } };
  };
  do {
    const r = await page(st.key); // stateObjectPropCapturedWriteDrop Direct
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
    clear();
  } while (st.key);
  return all;
}

// Capped reused-response loops, whole-response tests, and early matched-item returns.
export async function cappedReuseReturnKeyDirect() {
  const all = [];
  let r = await page(); // cappedReuseReturnKeyPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page(r.LastEvaluatedKey); // cappedReuseReturnKey Direct
    all.push(...(r.Items ?? []));
  }
  return { all, next: r.LastEvaluatedKey };
}

export async function cappedReuseReturnEncodedDirect() {
  const all = [];
  let r = await page(); // cappedReuseReturnEncodedPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page(r.LastEvaluatedKey); // cappedReuseReturnEncoded Direct
    all.push(...(r.Items ?? []));
  }
  return {
    all,
    next: r.LastEvaluatedKey ? JSON.stringify(r.LastEvaluatedKey) : undefined,
  };
}

export async function wholeRespWhileAndDirect() {
  const all = [];
  let r = await page(); // wholeRespWhileAndPre Direct
  all.push(...(r.Items ?? []));
  while (r && r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey); // wholeRespWhileAnd Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function wholeRespIfNotBreakTernaryDirect() {
  const all = [];
  let r: Awaited<ReturnType<typeof page>> | undefined;
  do {
    r = await page(r ? r.LastEvaluatedKey : undefined); // wholeRespIfNotBreakTernary Direct
    if (!r) break;
    all.push(...(r.Items ?? []));
  } while (r && r.LastEvaluatedKey);
  return all;
}

export async function wholeRespNullCheckDirect() {
  const all = [];
  let r = await page(); // wholeRespNullCheckPre Direct
  all.push(...(r.Items ?? []));
  while (r != null && r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey); // wholeRespNullCheck Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function wholeRespBoolTypeofInDirect() {
  const all = [];
  let r = await page(); // wholeRespBoolTypeofInPre Direct
  all.push(...(r.Items ?? []));
  while (Boolean(r) && typeof r === "object" && "LastEvaluatedKey" in r && r.LastEvaluatedKey) {
    r = await page(r.LastEvaluatedKey); // wholeRespBoolTypeofIn Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function findForOfReturnDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findForOfReturn Direct
    for (const i of r.Items ?? []) {
      if (i.id === id) return i;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findForOfDestructReturnDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findForOfDestructReturn Direct
    for (const { id: itemId, name } of r.Items ?? []) {
      if (itemId === id) return name;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findArrayFindReturnDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findArrayFindReturn Direct
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return hit;
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findArrayFindNeUndefDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findArrayFindNeUndef Direct
    const hit = (r.Items ?? []).find((i) => i.id === id);
    if (hit !== undefined) return hit.name;
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findNegContinueReturnDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findNegContinueReturn Direct
    const hit = r.Items?.find((i) => i.id === id);
    if (!hit) {
      key = r.LastEvaluatedKey;
      continue;
    }
    return hit;
  } while (key);
  return undefined;
}

export async function findLetBreakReturnDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  let hit: Record<string, any> | undefined;
  do {
    const r = await page(key); // findLetBreakReturn Direct
    hit = r.Items?.find((i) => i.id === id);
    if (hit) break;
    key = r.LastEvaluatedKey;
  } while (key);
  return hit;
}

export async function findDestructItemsDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const { Items, LastEvaluatedKey } = await page(key); // findDestructItems Direct
    const hit = Items?.find((i) => i.id === id);
    if (hit) return hit;
    key = LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findReuseWhileTrueDirect(id: string) {
  let r = await page(); // findReuseWhileTruePre Direct
  const seen: number[] = [];
  while (true) {
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return hit;
    if (!r.LastEvaluatedKey) break;
    r = await page(r.LastEvaluatedKey); // findReuseWhileTrue Direct
    seen.push((r.Items ?? []).length);
  }
  return seen.length ? undefined : undefined;
}

export async function findReuseForOfWhileTrueDirect(id: string) {
  let r = await page(); // findReuseForOfWhileTruePre Direct
  const seen: number[] = [];
  while (true) {
    for (const item of r.Items ?? []) {
      if (item.id === id) return item;
    }
    if (!r.LastEvaluatedKey) break;
    r = await page(r.LastEvaluatedKey); // findReuseForOfWhileTrue Direct
    seen.push((r.Items ?? []).length);
  }
  return seen.length ? undefined : undefined;
}

// Losing twins for capped reused-response, whole-response escape, and early returns.
export async function cappedReuseDropKeyDirect() {
  const all = [];
  let r = await page(); // cappedReuseDropKeyPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page(r.LastEvaluatedKey); // cappedReuseDropKey Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function cappedReuseNoArgDropDirect() {
  const all = [];
  let r = await page();
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page(); // cappedReuseNoArgDrop Direct
    all.push(...(r.Items ?? []));
  }
  return { all, next: r.LastEvaluatedKey };
}

export async function cappedReuseStaleKeyDropDirect() {
  const all = [];
  let r = await page(); // cappedReuseStaleKeyPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    const next = await page(r.LastEvaluatedKey); // cappedReuseStaleKeyDrop Direct
    all.push(...(next.Items ?? []));
  }
  return { all, next: r.LastEvaluatedKey };
}

export async function cappedReuseDeleteKeyDropDirect() {
  const all = [];
  let r = await page(); // cappedReuseDeleteKeyPre Direct
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await page(r.LastEvaluatedKey); // cappedReuseDeleteKeyDrop Direct
    all.push(...(r.Items ?? []));
    delete r.LastEvaluatedKey;
  }
  return { all, next: r.LastEvaluatedKey };
}

export async function wholeRespEscapeFnDropDirect(handle: (res: unknown) => void) {
  const all = [];
  let r = await page(); // wholeRespEscapeFnPre Direct
  all.push(...(r.Items ?? []));
  while (r && r.LastEvaluatedKey) {
    handle(r);
    r = await page(r.LastEvaluatedKey); // wholeRespEscapeFnDrop Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function wholeRespOrAliasDropDirect(fallback: unknown) {
  const all = [];
  let r = await page(); // wholeRespOrAliasPre Direct
  all.push(...(r.Items ?? []));
  while (r && r.LastEvaluatedKey) {
    const saved = r || fallback;
    if (saved) console.log(saved);
    r = await page(r.LastEvaluatedKey); // wholeRespOrAliasDrop Direct
    all.push(...(r.Items ?? []));
  }
  return all;
}

export async function wholeRespInvertedTernaryDirect() {
  const all = [];
  let r: Awaited<ReturnType<typeof page>> | undefined;
  do {
    r = await page(r ? undefined : r?.LastEvaluatedKey); // wholeRespInvertedTernary Direct
    if (!r) break;
    all.push(...(r.Items ?? []));
  } while (r && r.LastEvaluatedKey);
  return all;
}

export async function earlyReturnPartialListDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyReturnPartialList Direct
    all.push(...(r.Items ?? []));
    if (all.length >= 5) return all;
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function earlyReturnPartialListOnHitDirect(id: string) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyReturnPartialListOnHit Direct
    all.push(...(r.Items ?? []));
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return all;
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function earlyBreakPartialListDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyBreakPartialList Direct
    all.push(...(r.Items ?? []));
    if (all.length >= 5) break;
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function earlyReturnCountDirect() {
  let count = 0;
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyReturnCount Direct
    count += (r.Items ?? []).length;
    if (count >= 5) return count;
    key = r.LastEvaluatedKey;
  } while (key);
  return count;
}

export async function earlyReturnAllLengthDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyReturnAllLength Direct
    all.push(...(r.Items ?? []));
    if (all.length >= 5) return all.length;
    key = r.LastEvaluatedKey;
  } while (key);
  return 0;
}

export async function earlyReturnFlagSomeDirect(id: string) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyReturnFlagSome Direct
    all.push(...(r.Items ?? []));
    if (all.some((i) => i.id === id)) return true;
    key = r.LastEvaluatedKey;
  } while (key);
  return false;
}

export async function earlyReturnItemsSomeDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyReturnItemsSome Direct
    const found = r.Items?.some((i) => i.id === id);
    if (found) return found;
    key = r.LastEvaluatedKey;
  } while (key);
  return false;
}

export async function earlyReturnBoolHitDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // earlyReturnBoolHit Direct
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return Boolean(hit);
    key = r.LastEvaluatedKey;
  } while (key);
  return false;
}

export async function findUnguardedReturnDirect(id: string, early: boolean) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findUnguardedReturn Direct
    const hit = r.Items?.find((i) => i.id === id);
    if (early) return hit;
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findCappedBreakReturnDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  let hit: Record<string, any> | undefined;
  for (let i = 0; i < 10; i++) {
    const r = await page(key); // findCappedBreakReturn Direct
    hit = r.Items?.find((i) => i.id === id);
    if (hit) break;
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return hit;
}

export async function findKeyNotPassedDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(); // findKeyNotPassed Direct
    for (const i of r.Items ?? []) {
      if (i.id === id) return i;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findStaleKeyDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findStaleKey Direct
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return hit;
  } while (key);
  return undefined;
}

export async function findStraightLineNoLoopDirect(id: string) {
  const r = await page(); // findStraightLineNoLoop Direct
  const hit = r.Items?.find((i) => i.id === id);
  if (hit) return hit;
  return undefined;
}

export async function findStrictNeNullDropDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findStrictNeNullDrop Direct
    const hit = r.Items?.find((i) => i.id === id);
    if (hit !== null) return hit;
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findStrictEqNullElseDropDirect(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // findStrictEqNullElseDrop Direct
    const hit = r.Items?.find((i) => i.id === id);
    if (hit === null) {
    } else return hit;
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function inLastEvaluatedKeyOtherPropDropDirect() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await page(key); // inLastEvaluatedKeyOtherPropDrop Direct
    all.push(...(r.Items ?? []));
    const w = { next: r.LastEvaluatedKey };
    if (!("LastEvaluatedKey" in w)) return all;
    key = w.next;
  } while (key);
  return all;
}
