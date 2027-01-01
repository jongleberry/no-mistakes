import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "Tasks", Limit: 10 });

export async function encodedTernary() {
  const res = await client.send(query);
  const next = encode(res.LastEvaluatedKey);
  return { items: res.Items, cursor: next ? next : null };
}

export async function encodedSpread() {
  const res = await client.send(query);
  const next = encode(res.LastEvaluatedKey);
  return { items: res.Items, ...(next && { next }) };
}

export async function encodedGuarded() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  let next;
  if (key) next = encode(key);
  return { items: res.Items, cursor: next ? next : null };
}

export async function jsonTernary() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = JSON.stringify(key);
  return { items: res.Items, cursor: next ? next : null };
}

export async function jsonSpread() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = JSON.stringify(key);
  return { items: res.Items, ...(next && { next }) };
}

export async function jsonGuarded() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  let next;
  if (key) next = JSON.stringify(key);
  return { items: res.Items, cursor: next ? next : null };
}

export async function base64Ternary() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = Buffer.from(JSON.stringify(key)).toString("base64");
  return { items: res.Items, cursor: next ? next : null };
}

export async function base64Spread() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = Buffer.from(JSON.stringify(key)).toString("base64");
  return { items: res.Items, ...(next && { next }) };
}

export async function base64Guarded() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  let next;
  if (key) next = Buffer.from(JSON.stringify(key)).toString("base64");
  return { items: res.Items, cursor: next ? next : null };
}

export async function wrappedTernary() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = { key };
  return { items: res.Items, cursor: next ? next : null };
}

export async function wrappedSpread() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = { key };
  return { items: res.Items, ...(next && { next }) };
}

export async function wrappedGuarded() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  let next;
  if (key) next = { key };
  return { items: res.Items, cursor: next ? next : null };
}

export async function guardedSpread() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  let next;
  if (key) next = encode(key);
  return { items: res.Items, ...(next && { next }) };
}

export async function fieldTernary() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = key?.sk;
  return { items: res.Items, cursor: next ? next : null };
}

export async function fieldSpread() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const next = key?.sk;
  return { items: res.Items, ...(next && { next }) };
}

export async function fieldGuarded() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  let next;
  if (key) next = key?.sk;
  return { items: res.Items, cursor: next ? next : null };
}

export async function dropped() {
  const res = await client.send(query);
  const next = encode(res.LastEvaluatedKey);
  return { items: res.Items, cursor: next ? null : next };
}

export async function encodedField() {
  const res = await client.send(query);
  const key = res.LastEvaluatedKey;
  const part = key?.sk;
  const next = encode(part);
  return { items: res.Items, cursor: next ? next : null };
}
