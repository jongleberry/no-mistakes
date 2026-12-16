import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });

export async function catchFallbackCanDropOriginalCursorAfterBreak(mode) {
  const singlePageQuery = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :pk",
    Limit: 1,
  });
  let page = await client.send(query);
  switch (mode) {
    case "list":
      try {
        validate();
      } catch {
        page = await client.send(singlePageQuery);
      }
      break;
    default:
      return null;
  }
  return page.Items;
}
