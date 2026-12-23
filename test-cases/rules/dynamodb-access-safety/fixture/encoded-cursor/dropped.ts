import { DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
const other = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :other" });
const scan = new ScanCommand({ TableName: "orders" });

const encode = (key) => Buffer.from(JSON.stringify(key)).toString("base64url");

export async function logsKey() {
  const res = await client.send(query);
  console.log(encode(res.LastEvaluatedKey));
  return { items: res.Items };
}

export async function booleanOfKey() {
  const res = await client.send(query);
  return { items: res.Items, more: Boolean(res.LastEvaluatedKey) };
}

export async function doubleNegation() {
  const res = await client.send(query);
  return { items: res.Items, more: !!res.LastEvaluatedKey };
}

export async function typeOfKey() {
  const res = await client.send(query);
  return { items: res.Items, kind: typeof res.LastEvaluatedKey };
}

export async function comparedKey() {
  const res = await client.send(query);
  return { items: res.Items, more: res.LastEvaluatedKey !== undefined };
}

export async function memberOfKey() {
  const res = await client.send(query);
  return { items: res.Items, last: res.LastEvaluatedKey?.pk };
}

export async function unrelatedFlag(flag) {
  const res = await client.send(query);
  return { items: res.Items, cursor: flag ? encode(res.LastEvaluatedKey) : undefined };
}

export async function unrelatedGuard(flag) {
  const res = await client.send(query);
  return { items: res.Items, cursor: flag && encode(res.LastEvaluatedKey) };
}

export async function wrongDirection() {
  const res = await client.send(query);
  return { items: res.Items, cursor: res.LastEvaluatedKey ? undefined : encode(res.LastEvaluatedKey) };
}

export async function unrelatedFlagInConst(flag) {
  const res = await client.send(query);
  const next = flag ? encode(res.LastEvaluatedKey) : undefined;
  return { items: res.Items, next };
}

export async function otherResponseKey() {
  const res = await client.send(query);
  const second = await client.send(other);
  return { items: res.Items, cursor: encode(second.LastEvaluatedKey) };
}

export async function deletedBeforeEncoding() {
  const res = await client.send(query);
  delete res.LastEvaluatedKey;
  return { items: res.Items, cursor: encode(res.LastEvaluatedKey) };
}

export async function deletedBeforeConst() {
  const res = await client.send(query);
  delete res.LastEvaluatedKey;
  const next = encode(res.LastEvaluatedKey);
  return { items: res.Items, next };
}

export async function shadowedName(cached) {
  const res = await client.send(query);
  const items = res.Items;
  {
    const res = cached();
    return { items, cursor: encode(res.LastEvaluatedKey) };
  }
}

export async function closesOverKey() {
  const res = await client.send(query);
  return { items: res.Items, cursor: () => res.LastEvaluatedKey };
}

export async function scanLogsKey() {
  const res = await client.send(scan);
  console.log(res.LastEvaluatedKey);
  return { items: res.Items };
}

export async function responseJsonWithoutKey() {
  const res = await client.send(query);
  return Response.json({ items: res.Items });
}

export async function responseJsonBoolean() {
  const res = await client.send(query);
  return Response.json({ items: res.Items, more: Boolean(res.LastEvaluatedKey) });
}

export async function replySendWithoutKey(reply) {
  const res = await client.send(query);
  return reply.send({ items: res.Items });
}

export async function replySendBoolean(reply) {
  const res = await client.send(query);
  return reply.send({ items: res.Items, more: Boolean(res.LastEvaluatedKey) });
}

export async function jsonHelperWithoutKey(json) {
  const res = await client.send(query);
  return json({ items: res.Items });
}

export async function jsonHelperBoolean(json) {
  const res = await client.send(query);
  return json({ items: res.Items, more: Boolean(res.LastEvaluatedKey) });
}

export async function positionalWithoutKey(buildPage) {
  const res = await client.send(query);
  return buildPage(res.Items);
}

export async function positionalBoolean(buildPage) {
  const res = await client.send(query);
  return buildPage(res.Items, Boolean(res.LastEvaluatedKey));
}
