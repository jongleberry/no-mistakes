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

async function bareDirect(early: boolean) {
  const res = await page(10); // bare Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items; }
  await page(10, key);
}

async function bareOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // bare Options
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items; }
  await byOptions({ size: 10, key });
}

async function optionalDirect(early: boolean) {
  const res = await page(10); // optional Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res?.Items; }
  await page(10, key);
}

async function optionalOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // optional Options
  const key = res.LastEvaluatedKey;
  if (early) { return res?.Items; }
  await byOptions({ size: 10, key });
}

async function coalesceDirect(early: boolean) {
  const res = await page(10); // coalesce Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items ?? []; }
  await page(10, key);
}

async function coalesceOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // coalesce Options
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items ?? []; }
  await byOptions({ size: 10, key });
}

async function defaultRowsDirect(early: boolean) {
  const res = await page(10); // defaultRows Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items || []; }
  await page(10, key);
}

async function defaultRowsOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // defaultRows Options
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items || []; }
  await byOptions({ size: 10, key });
}

async function conditionalDirect(early: boolean) {
  const res = await page(10); // conditional Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items ? res.Items : []; }
  await page(10, key);
}

async function conditionalOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // conditional Options
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items ? res.Items : []; }
  await byOptions({ size: 10, key });
}

async function objectDirect(early: boolean) {
  const res = await page(10); // object Direct
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items }; }
  await page(10, key);
}

async function objectOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // object Options
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items }; }
  await byOptions({ size: 10, key });
}

async function objectDefaultDirect(early: boolean) {
  const res = await page(10); // objectDefault Direct
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items ?? [] }; }
  await page(10, key);
}

async function objectDefaultOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // objectDefault Options
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items ?? [] }; }
  await byOptions({ size: 10, key });
}

async function nestedDirect(early: boolean) {
  const res = await page(10); // nested Direct
  const key = res.LastEvaluatedKey;
  if (early) { return { data: { rows: res.Items } }; }
  await page(10, key);
}

async function nestedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // nested Options
  const key = res.LastEvaluatedKey;
  if (early) { return { data: { rows: res.Items } }; }
  await byOptions({ size: 10, key });
}

async function spreadDirect(early: boolean) {
  const res = await page(10); // spread Direct
  const key = res.LastEvaluatedKey;
  if (early) { return { ...{ rows: res.Items } }; }
  await page(10, key);
}

async function spreadOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // spread Options
  const key = res.LastEvaluatedKey;
  if (early) { return { ...{ rows: res.Items } }; }
  await byOptions({ size: 10, key });
}

async function arrayDirect(early: boolean) {
  const res = await page(10); // array Direct
  const key = res.LastEvaluatedKey;
  if (early) { return [res.Items]; }
  await page(10, key);
}

async function arrayOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // array Options
  const key = res.LastEvaluatedKey;
  if (early) { return [res.Items]; }
  await byOptions({ size: 10, key });
}

async function mapDirect(early: boolean) {
  const res = await page(10); // map Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items?.map(row => row.id); }
  await page(10, key);
}

async function mapOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // map Options
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items?.map(row => row.id); }
  await byOptions({ size: 10, key });
}

async function callDirect(early: boolean) {
  const res = await page(10); // call Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items.map(row => row.id); }
  await page(10, key);
}

async function callOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // call Options
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items.map(row => row.id); }
  await byOptions({ size: 10, key });
}

async function awaitedDirect(early: boolean) {
  const res = await page(10); // awaited Direct
  const key = res.LastEvaluatedKey;
  if (early) { return await Promise.resolve(res.Items); }
  await page(10, key);
}

async function awaitedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // awaited Options
  const key = res.LastEvaluatedKey;
  if (early) { return await Promise.resolve(res.Items); }
  await byOptions({ size: 10, key });
}

async function aliasDirect(early: boolean) {
  const res = await page(10); // alias Direct
  const key = res.LastEvaluatedKey;
  if (early) { const rows = res.Items; return rows; }
  await page(10, key);
}

async function aliasOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // alias Options
  const key = res.LastEvaluatedKey;
  if (early) { const rows = res.Items; return rows; }
  await byOptions({ size: 10, key });
}

async function destructuredDirect(early: boolean) {
  const res = await page(10); // destructured Direct
  const key = res.LastEvaluatedKey;
  if (early) { const { Items } = res; return Items; }
  await page(10, key);
}

async function destructuredOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // destructured Options
  const key = res.LastEvaluatedKey;
  if (early) { const { Items } = res; return Items; }
  await byOptions({ size: 10, key });
}

async function assignedDirect(early: boolean) {
  const res = await page(10); // assigned Direct
  const key = res.LastEvaluatedKey;
  if (early) { let rows; return (rows = res.Items); }
  await page(10, key);
}

async function assignedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // assigned Options
  const key = res.LastEvaluatedKey;
  if (early) { let rows; return (rows = res.Items); }
  await byOptions({ size: 10, key });
}

async function assertionDirect(early: boolean) {
  const res = await page(10); // assertion Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items!; }
  await page(10, key);
}

async function assertionOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // assertion Options
  const key = res.LastEvaluatedKey;
  if (early) { return res.Items!; }
  await byOptions({ size: 10, key });
}

async function computedDirect(early: boolean) {
  const res = await page(10); // computed Direct
  const key = res.LastEvaluatedKey;
  if (early) { return res["Items"]; }
  await page(10, key);
}

async function computedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // computed Options
  const key = res.LastEvaluatedKey;
  if (early) { return res["Items"]; }
  await byOptions({ size: 10, key });
}

async function overwrittenDirect(early: boolean) {
  const res = await page(10); // overwritten Direct
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items, next: key, ...{ next: undefined } }; }
  await page(10, key);
}

async function overwrittenOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // overwritten Options
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items, next: key, ...{ next: undefined } }; }
  await byOptions({ size: 10, key });
}

async function deletedDirect(early: boolean) {
  const res = await page(10); // deleted Direct
  const key = res.LastEvaluatedKey;
  if (early) { delete res.LastEvaluatedKey; return res; }
  await page(10, key);
}

async function deletedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // deleted Options
  const key = res.LastEvaluatedKey;
  if (early) { delete res.LastEvaluatedKey; return res; }
  await byOptions({ size: 10, key });
}

async function replacedDirect(early: boolean) {
  const res = await page(10); // replaced Direct
  const key = res.LastEvaluatedKey;
  if (early) { res.LastEvaluatedKey = undefined; return { res }; }
  await page(10, key);
}

async function replacedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // replaced Options
  const key = res.LastEvaluatedKey;
  if (early) { res.LastEvaluatedKey = undefined; return { res }; }
  await byOptions({ size: 10, key });
}

async function discardedDirect(early: boolean) {
  const res = await page(10); // discarded Direct
  const key = res.LastEvaluatedKey;
  if (early) { console.log(res.Items); return; }
  await page(10, key);
}

async function discardedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // discarded Options
  const key = res.LastEvaluatedKey;
  if (early) { console.log(res.Items); return; }
  await byOptions({ size: 10, key });
}

async function intactDirect(early: boolean) {
  const res = await page(10); // intact Direct
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items ?? [], next: key }; }
  await page(10, key);
}

async function intactOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // intact Options
  const key = res.LastEvaluatedKey;
  if (early) { return { rows: res.Items ?? [], next: key }; }
  await byOptions({ size: 10, key });
}

async function forwardedDirect(early: boolean) {
  const res = await page(10); // forwarded Direct
  const key = res.LastEvaluatedKey;
  if (early) { console.log(res.Items); await page(10, key); return; }
  await page(10, key);
}

async function forwardedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // forwarded Options
  const key = res.LastEvaluatedKey;
  if (early) { console.log(res.Items); await byOptions({ size: 10, key }); return; }
  await byOptions({ size: 10, key });
}

async function siblingDirect(early: boolean) {
  const res = await page(10); // sibling Direct
  const key = res.LastEvaluatedKey;
  if (early) { await page(10, key); return; }
  return res.Items ?? [];
}

async function siblingOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // sibling Options
  const key = res.LastEvaluatedKey;
  if (early) { await byOptions({ size: 10, key }); return; }
  return res.Items ?? [];
}

async function joinedDirect(early: boolean) {
  const res = await page(10); // joined Direct
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  if (early) await page(10, key);
}

async function joinedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // joined Options
  const key = res.LastEvaluatedKey;
  console.log(res.Items);
  if (early) await byOptions({ size: 10, key });
}

async function transformedDirect(early: boolean) {
  const res = await page(10); // transformed Direct
  const key = res.LastEvaluatedKey;
  if (early) return { rows: (res.Items ?? []).map(row => row.id) };
  await page(10, key);
}

async function transformedOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // transformed Options
  const key = res.LastEvaluatedKey;
  if (early) return { rows: (res.Items ?? []).map(row => row.id) };
  await byOptions({ size: 10, key });
}

async function sequenceDirect(early: boolean) {
  const res = await page(10); // sequence Direct
  const key = res.LastEvaluatedKey;
  if (early) return (console.log(key), res.Items);
  await page(10, key);
}

async function sequenceOptions(early: boolean) {
  const res = await byOptions({ size: 10 }); // sequence Options
  const key = res.LastEvaluatedKey;
  if (early) return (console.log(key), res.Items);
  await byOptions({ size: 10, key });
}
