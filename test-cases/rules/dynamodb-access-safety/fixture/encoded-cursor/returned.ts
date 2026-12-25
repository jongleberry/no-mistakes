import { DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
const scan = new ScanCommand({ TableName: "orders" });

const encode = (key) => Buffer.from(JSON.stringify(key)).toString("base64url");

export async function ternaryEncoded() {
  const res = await client.send(query);
  return { items: res.Items, cursor: res.LastEvaluatedKey ? encode(res.LastEvaluatedKey) : undefined };
}

export async function andEncoded() {
  const res = await client.send(query);
  return { items: res.Items, cursor: res.LastEvaluatedKey && encode(res.LastEvaluatedKey) };
}

export async function ternaryBare() {
  const res = await client.send(query);
  return { items: res.Items, cursor: res.LastEvaluatedKey ? res.LastEvaluatedKey : null };
}

export async function stringified() {
  const res = await client.send(query);
  return { items: res.Items, cursor: JSON.stringify(res.LastEvaluatedKey) };
}

export async function helperEncoded() {
  const res = await client.send(query);
  return { items: res.Items, cursor: encode(res.LastEvaluatedKey) };
}

export async function localConst() {
  const res = await client.send(query);
  const next = res.LastEvaluatedKey ? encode(res.LastEvaluatedKey) : undefined;
  return { items: res.Items, next };
}

export async function constOfConst() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const wrapped = key ? encode({ v: 1, key }) : undefined;
  const next = wrapped ?? null;
  return { items: res.Items, next };
}

export async function methodOnResult() {
  const res = await client.send(query);
  return {
    items: res.Items,
    cursor: Buffer.from(JSON.stringify(res.LastEvaluatedKey)).toString("base64url"),
  };
}

export async function negatedTernary() {
  const res = await client.send(query);
  return { items: res.Items, cursor: !res.LastEvaluatedKey ? null : encode(res.LastEvaluatedKey) };
}

export async function comparedTernary() {
  const res = await client.send(query);
  return {
    items: res.Items,
    cursor: res.LastEvaluatedKey !== undefined ? encode(res.LastEvaluatedKey) : undefined,
  };
}

export async function booleanTest() {
  const res = await client.send(query);
  return {
    items: res.Items,
    cursor: Boolean(res.LastEvaluatedKey) ? encode(res.LastEvaluatedKey) : null,
  };
}

export async function bothArms(compact) {
  const res = await client.send(query);
  return {
    items: res.Items,
    cursor: compact ? encode(res.LastEvaluatedKey) : JSON.stringify(res.LastEvaluatedKey),
  };
}

export async function containerArguments() {
  const res = await client.send(query);
  return { items: res.Items, cursor: encode({ v: 1, keys: [...[res.LastEvaluatedKey]] }) };
}

export async function templateLiteral() {
  const res = await client.send(query);
  return { items: res.Items, cursor: `v1.${encode(res.LastEvaluatedKey)}` };
}

export async function concatenated() {
  const res = await client.send(query);
  return { items: res.Items, cursor: "v1." + encode(res.LastEvaluatedKey) };
}

export async function awaitedCall(seal) {
  const res = await client.send(query);
  return { items: res.Items, cursor: (await seal(res.LastEvaluatedKey)) as string };
}

export async function constructed() {
  const res = await client.send(query);
  return { items: res.Items, cursor: new URLSearchParams({ c: res.LastEvaluatedKey }) };
}

export async function orAbsent() {
  const res = await client.send(query);
  return { items: res.Items, cursor: encode(res.LastEvaluatedKey) || null };
}

export async function optionalRead() {
  const res = await client.send(query);
  return { items: res.Items, cursor: encode(res?.LastEvaluatedKey) };
}

export async function responseBody() {
  const res = await client.send(query);
  return {
    statusCode: 200,
    body: JSON.stringify({ items: res.Items, cursor: res.LastEvaluatedKey }),
  };
}

export async function encodedBeforeDelete() {
  const res = await client.send(query);
  const next = encode(res.LastEvaluatedKey);
  delete res.LastEvaluatedKey;
  return { items: res.Items, next };
}

export async function localBooleanIsNotTheGlobal() {
  const Boolean = (value) => encode(value);
  const res = await client.send(query);
  return { items: res.Items, cursor: Boolean(res.LastEvaluatedKey) };
}

export async function scanEncoded() {
  const res = await client.send(scan);
  return { items: res.Items, cursor: res.LastEvaluatedKey && encode(res.LastEvaluatedKey) };
}

export async function responseJsonBare() {
  const res = await client.send(query);
  return Response.json({ items: res.Items, cursor: res.LastEvaluatedKey });
}

export async function responseJsonEncoded() {
  const res = await client.send(query);
  return Response.json({ items: res.Items, cursor: res.LastEvaluatedKey ? encode(res.LastEvaluatedKey) : undefined });
}

export async function replySendBare(reply) {
  const res = await client.send(query);
  return reply.send({ items: res.Items, cursor: res.LastEvaluatedKey });
}

export async function replySendEncoded(reply) {
  const res = await client.send(query);
  return reply.send({ items: res.Items, cursor: res.LastEvaluatedKey ? encode(res.LastEvaluatedKey) : undefined });
}

export async function jsonHelperBare(json) {
  const res = await client.send(query);
  return json({ items: res.Items, cursor: res.LastEvaluatedKey });
}

export async function jsonHelperEncoded(json) {
  const res = await client.send(query);
  return json({ items: res.Items, cursor: res.LastEvaluatedKey ? encode(res.LastEvaluatedKey) : undefined });
}

export async function positionalBare(buildPage) {
  const res = await client.send(query);
  return buildPage(res.Items, res.LastEvaluatedKey);
}

export async function positionalEncoded(buildPage) {
  const res = await client.send(query);
  return buildPage(res.Items, res.LastEvaluatedKey ? encode(res.LastEvaluatedKey) : undefined);
}

export async function memberOfKey() {
  const res = await client.send(query);
  return { items: res.Items, cursor: res.LastEvaluatedKey?.pk };
}

export async function orAbsentBare() {
  const res = await client.send(query);
  return { items: res.Items, cursor: res.LastEvaluatedKey || null };
}

export async function orEmpty() {
  const res = await client.send(query);
  return { items: res.Items, cursor: res.LastEvaluatedKey ?? "" };
}

export async function pageConst() {
  const res = await client.send(query);
  const page = { items: res.Items, cursor: res.LastEvaluatedKey };
  return page;
}

export async function coalescedConst() {
  const res = await client.send(query);
  const next = res.LastEvaluatedKey ?? null;
  return { items: res.Items, next };
}

export async function loopCopiedCursor() {
  let cursor;
  const items = [];
  do {
    const res = await client.send(
      new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }),
    );
    items.push(...res.Items);
    const next = res.LastEvaluatedKey ?? undefined;
    cursor = next;
  } while (cursor);
  return items;
}

export async function bracedGuard() {
  const res = await client.send(query);
  let next;
  if (res.LastEvaluatedKey) {
    next = res.LastEvaluatedKey;
  }
  return { items: res.Items, next };
}

export async function bracedEncodedGuard() {
  const res = await client.send(query);
  let next;
  if (res.LastEvaluatedKey) {
    next = encode(res.LastEvaluatedKey);
  }
  return { items: res.Items, next };
}

export async function conditionalSpread() {
  const res = await client.send(query);
  const next = res.LastEvaluatedKey;
  return { items: res.Items, ...(next && { next }) };
}

export async function tuple() {
  const res = await client.send(query);
  return [res.Items, res.LastEvaluatedKey];
}

export async function nested() {
  const res = await client.send(query);
  return { items: res.Items, page: { next: res.LastEvaluatedKey } };
}

export async function wholeConditional() {
  const res = await client.send(query);
  return res.LastEvaluatedKey
    ? { items: res.Items, next: encode(res.LastEvaluatedKey) }
    : { items: res.Items };
}

export async function constructedPage(Page) {
  const res = await client.send(query);
  return new Page(res.Items, res.LastEvaluatedKey);
}

export async function moreAndNext() {
  const res = await client.send(query);
  return { items: res.Items, hasMore: !!res.LastEvaluatedKey, next: encode(res.LastEvaluatedKey) };
}

export async function twoResponses() {
  const first = await client.send(query);
  const second = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :two" }));
  return { items: first.Items, more: second.Items, next: encode([first.LastEvaluatedKey, second.LastEvaluatedKey]) };
}

export async function guardedAfterSpread(defaults) {
  const res = await client.send(query);
  let next;
  if (res.LastEvaluatedKey) {
    next = { ...defaults, cursor: res.LastEvaluatedKey };
  }
  return { items: res.Items, next };
}

// The loops below follow the cursor, but have no page cap.
export async function loopOfSingleItems() {
  let cursor;
  const items = [];
  do {
    const res = await client.send(
      new QueryCommand({
        TableName: "orders",
        KeyConditionExpression: "pk = :pk",
        Limit: 1,
        ExclusiveStartKey: cursor,
      }),
    );
    items.push(...res.Items);
    const next = res.LastEvaluatedKey ?? undefined;
    cursor = next;
  } while (cursor);
  return items;
}

export async function loopThatCounts() {
  let cursor;
  let total = 0;
  do {
    const res = await client.send(
      new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }),
    );
    total += res.Count;
    const next = res?.LastEvaluatedKey;
    cursor = next;
  } while (cursor);
  return total;
}

export async function loopThatCountsByName() {
  let cursor;
  let total = 0;
  do {
    const res = await client.send(
      new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }),
    );
    total += res.Count;
    const next = res["LastEvaluatedKey"];
    cursor = next;
  } while (cursor);
  return total;
}
