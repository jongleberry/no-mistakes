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

async function plainDirect(early: boolean) {
  const res = await page(10); // plain Direct
  console.log(res.Items);
  await page(10, res.LastEvaluatedKey);
}

async function plainLossDirect(early: boolean) {
  const res = await page(10); // plainLoss Direct
  console.log(res.Items);
  console.log(res.LastEvaluatedKey);
}

async function guardedDirect(early: boolean) {
  const res = await page(10); // guarded Direct
  console.log(res.Items);
  if (res.LastEvaluatedKey) await page(10, res.LastEvaluatedKey);
}

async function guardedLossDirect(early: boolean) {
  const res = await page(10); // guardedLoss Direct
  console.log(res.Items);
  if (early) await page(10, res.LastEvaluatedKey);
}

async function missingDirect(early: boolean) {
  const res = await page(10); // missing Direct
  if (!res.LastEvaluatedKey) return res.Items;
  await page(10, res.LastEvaluatedKey);
}

async function missingLossDirect(early: boolean) {
  const res = await page(10); // missingLoss Direct
  if (early) return res.Items;
  await page(10, res.LastEvaluatedKey);
}

async function choiceDirect(early: boolean) {
  const res = await page(10); // choice Direct
  console.log(res.Items);
  res.LastEvaluatedKey ? await page(10, res.LastEvaluatedKey) : undefined;
}

async function choiceLossDirect(early: boolean) {
  const res = await page(10); // choiceLoss Direct
  console.log(res.Items);
  early ? await page(10, res.LastEvaluatedKey) : undefined;
}

async function andDirect(early: boolean) {
  const res = await page(10); // and Direct
  console.log(res.Items);
  res.LastEvaluatedKey && await page(10, res.LastEvaluatedKey);
}

async function andLossDirect(early: boolean) {
  const res = await page(10); // andLoss Direct
  console.log(res.Items);
  early && await page(10, res.LastEvaluatedKey);
}

async function savedDirect(early: boolean) {
  const res = await page(10); // saved Direct
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  if (key) await page(10, key);
}

async function savedLossDirect(early: boolean) {
  const res = await page(10); // savedLoss Direct
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  if (early && key) await page(10, key);
}

async function definedDirect(early: boolean) {
  const res = await page(10); // defined Direct
  console.log(res.Items);
  if (res.LastEvaluatedKey !== undefined) await page(10, res.LastEvaluatedKey);
}

async function definedLossDirect(early: boolean) {
  const res = await page(10); // definedLoss Direct
  console.log(res.Items);
  if (res.LastEvaluatedKey === undefined) await page(10, res.LastEvaluatedKey);
}

async function nonNullDirect(early: boolean) {
  const res = await page(10); // nonNull Direct
  console.log(res.Items);
  if (res.LastEvaluatedKey != null) await page(10, res.LastEvaluatedKey);
}

async function nonNullLossDirect(early: boolean) {
  const res = await page(10); // nonNullLoss Direct
  console.log(res.Items);
  if (res.LastEvaluatedKey == null) await page(10, res.LastEvaluatedKey);
}

async function chainDirect(early: boolean) {
  const res = await page(10); // chain Direct
  console.log(res.Items);
  if (early) await page(10, res.LastEvaluatedKey);
  else if (res.LastEvaluatedKey) await page(10, res.LastEvaluatedKey);
}

async function chainLossDirect(early: boolean) {
  const res = await page(10); // chainLoss Direct
  console.log(res.Items);
  if (early) console.log(res.LastEvaluatedKey);
  else if (res.LastEvaluatedKey) await page(10, res.LastEvaluatedKey);
}

async function switchedDirect(early: boolean) {
  const res = await page(10); // switched Direct
  console.log(res.Items);
  switch (res.LastEvaluatedKey) { case undefined: break; default: await page(10, res.LastEvaluatedKey); }
}

async function switchedLossDirect(early: boolean) {
  const res = await page(10); // switchedLoss Direct
  console.log(res.Items);
  switch (res.LastEvaluatedKey) { case undefined: await page(10, res.LastEvaluatedKey); break; default: break; }
}

async function whileKeyDirect(early: boolean) {
  const res = await page(10); // whileKey Direct
  console.log(res.Items);
  while (res.LastEvaluatedKey) { await page(10, res.LastEvaluatedKey); break; }
}

async function whileKeyLossDirect(early: boolean) {
  const res = await page(10); // whileKeyLoss Direct
  console.log(res.Items);
  while (early) { await page(10, res.LastEvaluatedKey); break; }
}

async function doOnceDirect(early: boolean) {
  const res = await page(10); // doOnce Direct
  console.log(res.Items);
  do { if (res.LastEvaluatedKey) await page(10, res.LastEvaluatedKey); } while (false);
}

async function doOnceLossDirect(early: boolean) {
  const res = await page(10); // doOnceLoss Direct
  console.log(res.Items);
  do { if (early) await page(10, res.LastEvaluatedKey); } while (false);
}

async function protectedDirect(early: boolean) {
  const res = await page(10); // protected Direct
  console.log(res.Items);
  try { if (res.LastEvaluatedKey) await page(10, res.LastEvaluatedKey); } finally { console.log(early); }
}

async function protectedLossDirect(early: boolean) {
  const res = await page(10); // protectedLoss Direct
  console.log(res.Items);
  try { if (early) await page(10, res.LastEvaluatedKey); } finally { console.log(early); }
}

async function oneArmDirect(early: boolean) {
  const res = await page(10); // oneArm Direct
  if (early) { console.log(res.Items); await page(10, res.LastEvaluatedKey); }
}

async function oneArmLossDirect(early: boolean) {
  const res = await page(10); // oneArmLoss Direct
  if (early) { console.log(res.Items); } else { await page(10, res.LastEvaluatedKey); }
}

async function lateReadDirect(early: boolean) {
  const res = await page(10); // lateRead Direct
  if (res.LastEvaluatedKey) await page(10, res.LastEvaluatedKey);
  console.log(res.Items);
}

async function lateReadLossDirect(early: boolean) {
  const res = await page(10); // lateReadLoss Direct
  if (early) { console.log(res.Items); await page(10, res.LastEvaluatedKey); }
  console.log(res.Items);
}

async function booleanSwitchDirect(early: boolean) {
  const res = await page(10); // booleanSwitch Direct
  console.log(res.Items);
  switch (Boolean(res.LastEvaluatedKey)) { case true: await page(10, res.LastEvaluatedKey); break; }
}

async function booleanSwitchLossDirect(early: boolean) {
  const res = await page(10); // booleanSwitchLoss Direct
  console.log(res.Items);
  switch (early) { case true: await page(10, res.LastEvaluatedKey); break; }
}

async function savedReturnDirect(early: boolean) {
  const res = await page(10); // savedReturn Direct
  const key = res.LastEvaluatedKey;
  if (!key) return res.Items;
  await page(10, key);
  return res.Items;
}

async function savedReturnLossDirect(early: boolean) {
  const res = await page(10); // savedReturnLoss Direct
  const key = res.LastEvaluatedKey;
  if (early) return res.Items;
  await page(10, key);
  return res.Items;
}

async function falseCaseDirect(early: boolean) {
  const res = await page(10); // falseCase Direct
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  switch (Boolean(key)) { case false: break; default: await page(10, key); }
}

async function falseCaseLossDirect(early: boolean) {
  const res = await page(10); // falseCaseLoss Direct
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  switch (early) { case false: break; default: await page(10, key); }
}

async function absentOnlyDirect(early: boolean) {
  const res = await page(10); // absentOnly Direct
  const key = res.LastEvaluatedKey;
  if (!key) { console.log(res.Items); await page(10, key); }
}

async function returnedKeyDirect(early: boolean) {
  const res = await page(10); // returnedKey Direct
  const key = res.LastEvaluatedKey;
  if (!key) return res.Items;
  return { items: res.Items, cursor: key };
}

async function derivedLossDirect(early: boolean) {
  const res = await page(10); // derivedLoss Direct
  const key = res.LastEvaluatedKey;
  const part = key?.sk;
  if (!part && early) return res.Items;
  await page(10, key);
}

async function deletedLossDirect(early: boolean) {
  const res = await page(10); // deletedLoss Direct
  const key = res.LastEvaluatedKey;
  delete res.LastEvaluatedKey;
  if (!res.LastEvaluatedKey) return res.Items;
  await page(10, key);
}

async function caughtLossDirect(early: boolean) {
  const res = await page(10); // caughtLoss Direct
  const key = res.LastEvaluatedKey;
  try { if (early) throw Error(); await page(10, key); } catch { return res.Items; }
}

async function breakLossDirect(early: boolean) {
  const res = await page(10); // breakLoss Direct
  const key = res.LastEvaluatedKey;
  while (key) { if (early) break; await page(10, key); break; }
  return res.Items;
}

async function forOfLossDirect(retries: number[]) {
  const res = await page(10); // forOfLoss Direct
  const key = res.LastEvaluatedKey;
  for (const retry of retries) { await page(10, key); }
  return res.Items;
}

async function countedLossDirect(retries: number[]) {
  const res = await page(10); // countedLoss Direct
  const key = res.LastEvaluatedKey;
  for (let i = 0; i < retries.length; i++) { await page(10, key); }
  return res.Items;
}

async function forInLossDirect(retries: number[]) {
  const res = await page(10); // forInLoss Direct
  const key = res.LastEvaluatedKey;
  for (const i in retries) { await page(10, key); }
  return res.Items;
}

async function mixedReturnDirect(early: boolean) {
  const res = await page(10); // mixedReturn Direct
  const key = res.LastEvaluatedKey;
  await page(10, key);
  if (early) return res.Items;
  return res;
}
