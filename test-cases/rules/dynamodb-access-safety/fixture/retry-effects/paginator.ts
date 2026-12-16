import { DynamoDBClient, paginateQuery, ScanCommand, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const input = { TableName: "orders" };
(() => {
  var pages = paginateQuery({ client, extra: (x) => x, nested: client.send(new ScanCommand(input)) }, input);
})();

export async function resume(cursor) {
  while (cursor) {
    const page = await client.send(new QueryCommand({
      TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor,
    }));
    cursor &&= page.LastEvaluatedKey;
  }
}
