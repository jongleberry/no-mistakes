import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });

export async function logsAndDropsCursor() {
  const page = await client.send(query);
  if (page["LastEvaluatedKey"]) console.debug(page.LastEvaluatedKey);
  return page.Items;
}

export async function logsAliasAndDropsCursor() {
  const page = await client.send(query);
  const { LastEvaluatedKey: cursor } = page;
  console.debug(cursor);
  return { items: page.Items };
}

export async function dropsCursorWithoutReadingIt() {
  const page = await client.send(query);
  return page.Items;
}

export async function logsAndForwardsCursor() {
  const page = await client.send(query);
  console.debug(page.LastEvaluatedKey);
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function returnsItemsWhenCursorIsAbsent() {
  const page = await client.send(query);
  if (page.LastEvaluatedKey === undefined) return page.Items;
  return { items: page.Items, next: page["LastEvaluatedKey"] };
}

export async function overwritesCursorProjection() {
  const page = await client.send(query);
  return { items: page.Items, next: page.LastEvaluatedKey, ...{ next: undefined } };
}

export async function forwardsCapturedCursor() {
  const page = await client.send(query);
  const { LastEvaluatedKey: cursor } = page;
  delete page.LastEvaluatedKey;
  return { items: page.Items, next: cursor };
}

export async function returnsMutableAlias(flag) {
  const page = await client.send(query);
  let cursor = page.LastEvaluatedKey;
  if (flag) cursor = undefined;
  return { items: page.Items, next: cursor };
}

export async function returnsCursorWhenPresent() {
  const page = await client.send(query);
  let next;
  if (page["LastEvaluatedKey"]) next = page.LastEvaluatedKey;
  return { items: page.Items, next };
}
