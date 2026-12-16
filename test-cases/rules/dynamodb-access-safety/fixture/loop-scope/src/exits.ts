import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function firstPage(keys, cursor) {
  for (const key of keys) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor, Limit: 1 }));
    const next = page.LastEvaluatedKey;
    if (page.Items?.length) {
      cursor = next;
      if (cursor) console.debug(cursor);
      return { key, items: page.Items, cursor };
    }
  }
}

export async function continuePages(cursor, mode) {
  while (true) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (cursor) continue;
    break;
  }
  while (cursor) {
    switch (mode) {
      case "next": {
        const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
        cursor = page.LastEvaluatedKey;
        break;
      }
      default: return;
    }
  }
}

export async function labels(cursor) {
  pages: while (true) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    for (const row of page.Items) {
      if (more(row)) continue pages;
      break;
    }
    break;
  }
  while (true) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    for (const row of page.Items) {
      if (more(row)) continue;
      break;
    }
    break;
  }
}
