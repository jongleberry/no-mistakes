import { DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, QueryCommand, type QueryCommandInput } from "@aws-sdk/lib-dynamodb";

const db = DynamoDBDocumentClient.from(new DynamoDBClient({}));
type Options = { size: number; key?: QueryCommandInput["ExclusiveStartKey"] };
const byOptions = ({ size, key }: Options) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    Limit: size,
    ExclusiveStartKey: key,
  }));

export async function doWhileOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // doWhile Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function whileTrueOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await byOptions({ size: 10, key }); // whileTrue Options
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function* asyncGenOptions() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // asyncGen Options
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
  } while (key);
}

export async function constOptsOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts = { size: 10, key };
    const r = await byOptions(opts); // constOpts Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function doWhileLogOnlyOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // doWhileLogOnly Options
    all.push(...(r.Items ?? []));
    console.log(r.LastEvaluatedKey);
  } while (key);
  return all;
}

export async function doWhileBreakFirstOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // doWhileBreakFirst Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    break;
  } while (key);
  return all;
}

export async function doWhileNeverPassedOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10 }); // doWhileNeverPassed Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function doWhileSomeAssignOptions(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // doWhileSomeAssign Options
    all.push(...(r.Items ?? []));
    if (flag) key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function doWhileSomeArgOptions(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key: flag ? key : undefined }); // doWhileSomeArg Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function whileTrueLogOnlyOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await byOptions({ size: 10, key }); // whileTrueLogOnly Options
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    console.log(r.LastEvaluatedKey);
  }
  return all;
}

export async function whileTrueBreakFirstOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await byOptions({ size: 10, key }); // whileTrueBreakFirst Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    break;
  }
  return all;
}

export async function whileTrueNeverPassedOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await byOptions({ size: 10 }); // whileTrueNeverPassed Options
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function whileTrueSomeAssignOptions(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await byOptions({ size: 10, key }); // whileTrueSomeAssign Options
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    if (flag) key = r.LastEvaluatedKey;
  }
  return all;
}

export async function whileTrueSomeArgOptions(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  while (true) {
    const r = await byOptions({ size: 10, key: flag ? key : undefined }); // whileTrueSomeArg Options
    all.push(...(r.Items ?? []));
    if (!r.LastEvaluatedKey) break;
    key = r.LastEvaluatedKey;
  }
  return all;
}

export async function* asyncGenLogOnlyOptions() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // asyncGenLogOnly Options
    yield* r.Items ?? [];
    console.log(r.LastEvaluatedKey);
  } while (key);
}

export async function* asyncGenBreakFirstOptions() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // asyncGenBreakFirst Options
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
    break;
  } while (key);
}

export async function* asyncGenNeverPassedOptions() {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10 }); // asyncGenNeverPassed Options
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
  } while (key);
}

export async function* asyncGenSomeAssignOptions(flag: boolean) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // asyncGenSomeAssign Options
    yield* r.Items ?? [];
    if (flag) key = r.LastEvaluatedKey;
  } while (key);
}

export async function* asyncGenSomeArgOptions(flag: boolean) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key: flag ? key : undefined }); // asyncGenSomeArg Options
    yield* r.Items ?? [];
    key = r.LastEvaluatedKey;
  } while (key);
}

export async function overwrittenOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key, key: undefined }); // overwritten Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function spreadOptions(extra: Record<string, unknown>) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key, ...extra }); // spread Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function mutateConstOptsOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts = { size: 10, key };
    opts.key = undefined;
    const r = await byOptions(opts); // mutateConstOpts Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function spreadNestedOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, ...{ key } }); // spreadNested Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function methodOverrideDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key, get key() { return undefined; } }); // methodOverrideDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function tryCatchMutateOptsDropOptions(flag: boolean) {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    try {
      if (flag) {
        delete opts.key;
        throw new Error("x");
      }
      opts.size = 20;
    } catch {
      console.log("err");
    }
    const r = await byOptions(opts); // tryCatchMutateOptsDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function capturedOptionsMutateDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    const clear = () => {
      opts.key = undefined;
    };
    clear();
    const r = await byOptions(opts); // capturedOptionsMutateDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function capturedOptionsDeleteDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    const clear = () => {
      delete opts.key;
    };
    clear();
    const r = await byOptions(opts); // capturedOptionsDeleteDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function argEvalOrderAcceptOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ key, size: ((key = undefined), 10) }); // argEvalOrderAccept Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function argEvalOrderDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: ((key = undefined), 10), key }); // argEvalOrderDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function destructureMemberTargetDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    ([opts.key] = [undefined]);
    const r = await byOptions(opts); // destructureMemberTargetDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function forOfMemberTargetDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    for (opts.key of [undefined]) {}
    const r = await byOptions(opts); // forOfMemberTargetDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function memberUpdateDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: any = { size: 10, key };
    opts.key++;
    const r = await byOptions(opts); // memberUpdateDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function aliasMutateDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    const alias = opts;
    alias.key = undefined;
    const r = await byOptions(opts); // aliasMutateDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function spreadOverrideDropOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    const r = await byOptions({ ...opts, key: undefined }); // spreadOverrideDrop Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function spreadKeepOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const opts: Options = { size: 10, key };
    const r = await byOptions({ ...opts, size: 20 }); // spreadKeep Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
  } while (key);
  return all;
}

export async function stateObjectPropOptions() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await byOptions({ size: 10, key: st.key }); // stateObjectProp Options
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

export async function cappedForReturnKeyOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await byOptions({ size: 10, key }); // cappedForReturnKey Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return { all, next: key };
}

export async function stateObjectPropNeverPassedDropOptions() {
  const all = [];
  const st: { key?: QueryCommandInput["ExclusiveStartKey"] } = { key: undefined };
  do {
    const r = await byOptions({ size: 10 }); // stateObjectPropNeverPassedDrop Options
    all.push(...(r.Items ?? []));
    st.key = r.LastEvaluatedKey;
  } while (st.key);
  return all;
}

export async function cappedForDropKeyOptions() {
  const all = [];
  let key: QueryCommandInput["ExclusiveStartKey"];
  for (let i = 0; i < 10; i++) {
    const r = await byOptions({ size: 10, key }); // cappedForDropKey Options
    all.push(...(r.Items ?? []));
    key = r.LastEvaluatedKey;
    if (!key) break;
  }
  return all;
}

export async function cappedReuseReturnKeyOptions() {
  const all = [];
  let r = await byOptions({ size: 10 }); // cappedReuseReturnKeyPre Options
  all.push(...(r.Items ?? []));
  while (r.LastEvaluatedKey && all.length < 5) {
    r = await byOptions({ size: 10, key: r.LastEvaluatedKey }); // cappedReuseReturnKey Options
    all.push(...(r.Items ?? []));
  }
  return { all, next: r.LastEvaluatedKey };
}

export async function findArrayFindReturnOptions(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // findArrayFindReturn Options
    const hit = r.Items?.find((i) => i.id === id);
    if (hit) return hit;
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}

export async function findForOfReturnOptions(id: string) {
  let key: QueryCommandInput["ExclusiveStartKey"];
  do {
    const r = await byOptions({ size: 10, key }); // findForOfReturn Options
    for (const i of r.Items ?? []) {
      if (i.id === id) return i;
    }
    key = r.LastEvaluatedKey;
  } while (key);
  return undefined;
}
