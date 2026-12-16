import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const primary = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
const fallback = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :fallback" });

export async function readsFallbackItems() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return page.Items;
}

export async function forwardsFallbackResponse() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return page;
}

export async function readsBeforeDeleting(strip) {
  const page = await client.send(primary);
  if (strip && page.LastEvaluatedKey) delete page.LastEvaluatedKey;
  return page;
}

export async function canDeleteBeforeReading(strip) {
  const page = await client.send(primary);
  if (strip || page.LastEvaluatedKey) delete page.LastEvaluatedKey;
  return page;
}
