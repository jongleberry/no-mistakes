import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const primary = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
const fallback = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :fallback" });

export async function readsFallbackItems() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return page.Items;
}

export async function forwardsFallbackResponse() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return page;
}

export async function readsBeforeDeleting(strip) {
  const page = await client.send(primary);
  if (strip && page.LastEvaluatedKey) delete page.LastEvaluatedKey;
  return page;
}

export async function canDeleteBeforeReading(strip) {
  const page = await client.send(primary);
  if (strip || page.LastEvaluatedKey) delete page.LastEvaluatedKey;
  return page;
}

export async function forwardsSelectedCursor() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function forwardsDifferentCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  return { items: page.Items, next: original.LastEvaluatedKey };
}

export async function forwardsClearedCursor() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function conditionallyCopiesWithoutCursor(omitCursor) {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  omitCursor && (page = { ...page, LastEvaluatedKey: undefined });
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function conditionallyPairsOldCursor(refresh) {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  const saved = page;
  if (refresh) {
    page = await client.send(primary);
  }
  return { items: page.Items, next: saved.LastEvaluatedKey };
}

export async function onlyClearsFallbackCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  if (page !== original) delete page.LastEvaluatedKey;
  return { items: original.Items, next: original.LastEvaluatedKey };
}

export async function canClearOriginalCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return { items: original.Items, next: original.LastEvaluatedKey };
}
