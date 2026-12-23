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
