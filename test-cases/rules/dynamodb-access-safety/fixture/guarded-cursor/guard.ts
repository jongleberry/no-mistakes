import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function read(entries) {
  for (const entry of entries) {
    let cursor = entry.cursor;
    if (!cursor) continue;
    const page = await client.send(new QueryCommand({
      TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    cursor ??= page.LastEvaluatedKey;
  }
}

export async function fallback(entries) {
  for (const entry of entries) {
    let cursor = entry.cursor;
    if (!cursor) continue;
    const page = await client.send(new QueryCommand({
      TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    cursor ||= page.LastEvaluatedKey;
  }
}

export async function advance(entries) {
  for (const entry of entries) {
    let cursor = entry.cursor;
    if (!cursor) continue;
    const page = await client.send(new QueryCommand({
      TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    cursor &&= page.LastEvaluatedKey;
  }
}

export async function reset(entries) {
  for (const entry of entries) {
    let cursor = entry.cursor;
    if (!cursor) continue;
    const page = await client.send(new QueryCommand({
      TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    cursor = entry.next;
    cursor ??= page.LastEvaluatedKey;
  }
}

export async function captured(entries) {
  for (const entry of entries) {
    let cursor = entry.cursor;
    const clear = () => { cursor = undefined; };
    if (!cursor) continue;
    const page = await client.send(new QueryCommand({
      TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    clear();
    cursor ??= page.LastEvaluatedKey;
  }
}

export async function returned(entries) {
  for (const entry of entries) {
    let cursor = entry.cursor;
    if (!cursor) continue;
    const page = await client.send(new QueryCommand({
      Limit: 25, TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    cursor ??= page.LastEvaluatedKey;
    return { items: page.Items, next: page["LastEvaluatedKey"] };
  }
}

export async function dropped(entries) {
  for (const entry of entries) {
    let cursor = entry.cursor;
    if (!cursor) continue;
    const page = await client.send(new QueryCommand({
      Limit: 25, TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    cursor ??= page.LastEvaluatedKey;
    return { items: page.Items, next: entry.next };
  }
}
