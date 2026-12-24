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
