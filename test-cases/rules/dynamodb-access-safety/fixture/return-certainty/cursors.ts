import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const primary = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
const fallback = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :fallback" });

export async function dropsCursorOnDefiniteExit(strip) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items: items ?? [] };
  }
  return { items };
}

export async function forwardsCursorOnDefiniteExit(strip) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items: items ?? [] };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function computedNullCannotSupplyCursor(label) {
  const page = await client.send(primary);
  return { [label]: null, items: page.Items };
}

export async function computedValueMaySupplyCursor(label, value) {
  const page = await client.send(primary);
  return { [label]: value, items: page.Items };
}

export async function computedArrayMaySupplyCursor(label) {
  const page = await client.send(primary);
  return { [label]: [page], items: page.Items };
}

export async function returnsPossiblyStrippedPageWithItems() {
  const original = await client.send(primary);
  let selected = original;
  !original.Count && (selected = await client.send(fallback));
  delete selected.LastEvaluatedKey;
  return { page: original, items: original.Items };
}

export async function returnsIntactPageWithItems() {
  const original = await client.send(primary);
  return { page: original, items: original.Items };
}

export async function deletesMetadataFromSelectedPage(includeCount) {
  const original = await client.send(primary);
  let selected = original;
  !original.Count && (selected = await client.send(fallback));
  delete selected[includeCount ? "Count" : "ScannedCount"];
  return { page: original, items: original.Items };
}

export async function deletesUnknownKeyFromSelectedPage(key) {
  const original = await client.send(primary);
  let selected = original;
  !original.Count && (selected = await client.send(fallback));
  delete selected[key];
  return { page: original, items: original.Items };
}
