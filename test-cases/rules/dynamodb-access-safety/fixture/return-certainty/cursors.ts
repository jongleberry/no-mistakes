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
