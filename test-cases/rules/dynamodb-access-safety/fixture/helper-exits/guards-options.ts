import { DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, QueryCommand, type QueryCommandInput } from "@aws-sdk/lib-dynamodb";

const db = DynamoDBDocumentClient.from(new DynamoDBClient({}));
const page = (size: number, key?: QueryCommandInput["ExclusiveStartKey"]) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    Limit: size,
    ExclusiveStartKey: key,
  }));

type Options = { size: number; key?: QueryCommandInput["ExclusiveStartKey"] };
const byOptions = ({ size, key }: Options) =>
  db.send(new QueryCommand({
    TableName: "Tasks",
    KeyConditionExpression: "ownerId = :id",
    ExpressionAttributeValues: { ":id": "a" },
    Limit: size,
    ExclusiveStartKey: key,
  }));

async function plainOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // plain Options
  console.log(res.Items);
  await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function plainLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // plainLoss Options
  console.log(res.Items);
  console.log(res.LastEvaluatedKey);
}

async function guardedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // guarded Options
  console.log(res.Items);
  if (res.LastEvaluatedKey) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function guardedLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // guardedLoss Options
  console.log(res.Items);
  if (early) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function missingOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // missing Options
  if (!res.LastEvaluatedKey) return res.Items;
  await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function missingLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // missingLoss Options
  if (early) return res.Items;
  await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function choiceOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // choice Options
  console.log(res.Items);
  res.LastEvaluatedKey ? await byOptions({ size: 10, key: res.LastEvaluatedKey }) : undefined;
}

async function choiceLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // choiceLoss Options
  console.log(res.Items);
  early ? await byOptions({ size: 10, key: res.LastEvaluatedKey }) : undefined;
}

async function andOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // and Options
  console.log(res.Items);
  res.LastEvaluatedKey && await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function andLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // andLoss Options
  console.log(res.Items);
  early && await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function savedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // saved Options
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  if (key) await byOptions({ size: 10, key: key });
}

async function savedLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // savedLoss Options
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  if (early && key) await byOptions({ size: 10, key: key });
}

async function definedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // defined Options
  console.log(res.Items);
  if (res.LastEvaluatedKey !== undefined) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function definedLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // definedLoss Options
  console.log(res.Items);
  if (res.LastEvaluatedKey === undefined) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function nonNullOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // nonNull Options
  console.log(res.Items);
  if (res.LastEvaluatedKey != null) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function nonNullLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // nonNullLoss Options
  console.log(res.Items);
  if (res.LastEvaluatedKey == null) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function chainOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // chain Options
  console.log(res.Items);
  if (early) await byOptions({ size: 10, key: res.LastEvaluatedKey });
  else if (res.LastEvaluatedKey) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function chainLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // chainLoss Options
  console.log(res.Items);
  if (early) console.log(res.LastEvaluatedKey);
  else if (res.LastEvaluatedKey) await byOptions({ size: 10, key: res.LastEvaluatedKey });
}

async function switchedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // switched Options
  console.log(res.Items);
  switch (res.LastEvaluatedKey) { case undefined: break; default: await byOptions({ size: 10, key: res.LastEvaluatedKey }); }
}

async function switchedLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // switchedLoss Options
  console.log(res.Items);
  switch (res.LastEvaluatedKey) { case undefined: await byOptions({ size: 10, key: res.LastEvaluatedKey }); break; default: break; }
}

async function whileKeyOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // whileKey Options
  console.log(res.Items);
  while (res.LastEvaluatedKey) { await byOptions({ size: 10, key: res.LastEvaluatedKey }); break; }
}

async function whileKeyLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // whileKeyLoss Options
  console.log(res.Items);
  while (early) { await byOptions({ size: 10, key: res.LastEvaluatedKey }); break; }
}

async function doOnceOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // doOnce Options
  console.log(res.Items);
  do { if (res.LastEvaluatedKey) await byOptions({ size: 10, key: res.LastEvaluatedKey }); } while (false);
}

async function doOnceLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // doOnceLoss Options
  console.log(res.Items);
  do { if (early) await byOptions({ size: 10, key: res.LastEvaluatedKey }); } while (false);
}

async function protectedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // protected Options
  console.log(res.Items);
  try { if (res.LastEvaluatedKey) await byOptions({ size: 10, key: res.LastEvaluatedKey }); } finally { console.log(early); }
}

async function protectedLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // protectedLoss Options
  console.log(res.Items);
  try { if (early) await byOptions({ size: 10, key: res.LastEvaluatedKey }); } finally { console.log(early); }
}

async function oneArmOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // oneArm Options
  if (early) { console.log(res.Items); await byOptions({ size: 10, key: res.LastEvaluatedKey }); }
}

async function oneArmLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // oneArmLoss Options
  if (early) { console.log(res.Items); } else { await byOptions({ size: 10, key: res.LastEvaluatedKey }); }
}

async function lateReadOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // lateRead Options
  if (res.LastEvaluatedKey) await byOptions({ size: 10, key: res.LastEvaluatedKey });
  console.log(res.Items);
}

async function lateReadLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // lateReadLoss Options
  if (early) { console.log(res.Items); await byOptions({ size: 10, key: res.LastEvaluatedKey }); }
  console.log(res.Items);
}

async function booleanSwitchOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // booleanSwitch Options
  console.log(res.Items);
  switch (Boolean(res.LastEvaluatedKey)) { case true: await byOptions({ size: 10, key: res.LastEvaluatedKey }); break; }
}

async function booleanSwitchLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // booleanSwitchLoss Options
  console.log(res.Items);
  switch (early) { case true: await byOptions({ size: 10, key: res.LastEvaluatedKey }); break; }
}

async function savedReturnOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // savedReturn Options
  const key = res.LastEvaluatedKey;
  if (!key) return res.Items;
  await byOptions({ size: 10, key });
  return res.Items;
}

async function savedReturnLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // savedReturnLoss Options
  const key = res.LastEvaluatedKey;
  if (early) return res.Items;
  await byOptions({ size: 10, key });
  return res.Items;
}

async function falseCaseOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // falseCase Options
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  switch (Boolean(key)) { case false: break; default: await byOptions({ size: 10, key }); }
}

async function falseCaseLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // falseCaseLoss Options
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  switch (early) { case false: break; default: await byOptions({ size: 10, key }); }
}

async function absentOnlyOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // absentOnly Options
  const key = res.LastEvaluatedKey;
  if (!key) { console.log(res.Items); await byOptions({ size: 10, key }); }
}

async function returnedKeyOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // returnedKey Options
  const key = res.LastEvaluatedKey;
  if (!key) return res.Items;
  return { items: res.Items, cursor: key };
}

async function derivedLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // derivedLoss Options
  const key = res.LastEvaluatedKey;
  const part = key?.sk;
  if (!part && early) return res.Items;
  await byOptions({ size: 10, key });
}

async function deletedLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // deletedLoss Options
  const key = res.LastEvaluatedKey;
  delete res.LastEvaluatedKey;
  if (!res.LastEvaluatedKey) return res.Items;
  await byOptions({ size: 10, key });
}

async function caughtLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // caughtLoss Options
  const key = res.LastEvaluatedKey;
  try { if (early) throw Error(); await byOptions({ size: 10, key }); } catch { return res.Items; }
}

async function breakLossOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // breakLoss Options
  const key = res.LastEvaluatedKey;
  while (key) { if (early) break; await byOptions({ size: 10, key }); break; }
  return res.Items;
}

async function forOfLossOptions(retries: number[]) {
  const res = await byOptions({ size: 10 }); // forOfLoss Options
  const key = res.LastEvaluatedKey;
  for (const retry of retries) { await byOptions({ size: 10, key }); }
  return res.Items;
}

async function countedLossOptions(retries: number[]) {
  const res = await byOptions({ size: 10 }); // countedLoss Options
  const key = res.LastEvaluatedKey;
  for (let i = 0; i < retries.length; i++) { await byOptions({ size: 10, key }); }
  return res.Items;
}

async function forInLossOptions(retries: number[]) {
  const res = await byOptions({ size: 10 }); // forInLoss Options
  const key = res.LastEvaluatedKey;
  for (const i in retries) { await byOptions({ size: 10, key }); }
  return res.Items;
}

async function mixedReturnOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // mixedReturn Options
  const key = res.LastEvaluatedKey;
  await byOptions({ size: 10, key });
  if (early) return res.Items;
  return res;
}
