import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function counted(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    pagesRead += 1;
  } while (cursor && pagesRead < 5);
  return cursor;
}

export async function stopped(cursor) {
  let requests = 0;
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (++requests >= 5) break;
  }
  return cursor;
}

export async function neverGrows(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
  } while (cursor && pagesRead < 5);
  return cursor;
}

export async function reset(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    pagesRead += 1;
    if (page.Items.length === 0) pagesRead = 0;
  } while (cursor && pagesRead < 5);
  return cursor;
}

export async function noLimit(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    pagesRead += 1;
  } while (cursor);
  return pagesRead;
}

export async function limitMoves(cursor) {
  let offset = 0;
  let total = 1;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    offset += 1;
    total = offset + 1;
  } while (cursor && offset < total);
  return cursor;
}

export async function limitMovesInFor(cursor, total) {
  for (let n = 0; n < total; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (cursor) total += 1;
  }
  return cursor;
}

export async function limitMovesBeforeContinue(cursor, total) {
  let n = 0;
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (++n >= total) break;
    if (page.Items.length === 0) {
      total += 1;
      continue;
    }
  }
  return cursor;
}

export async function limitReadFromPage(cursor) {
  let n = 0;
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    const total = page.Count;
    if (++n >= total) break;
  }
  return cursor;
}

export async function limitFromCaller(cursor, maxPages) {
  let n = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    n += 1;
  } while (cursor && n < maxPages);
  for (let i = 0; i < maxPages; i++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
  }
  return cursor;
}

export async function limitNameInCallback(cursor, max) {
  let largest = 0;
  for (let n = 0; n < max; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    largest = page.Items.reduce((max, item) => Math.max(max, item.size), largest);
    if (!cursor) break;
  }
  return { cursor, largest };
}

export async function counterNameInCallback(cursor, max) {
  const rows = [];
  for (let n = 0; n < max; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    rows.push(...page.Items.map(function (n) { return n.id; }));
    if (!cursor) break;
  }
  return { cursor, rows };
}
