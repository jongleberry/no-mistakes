import { DynamoDBClient, paginateQuery, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function pages() {
  const pages = paginateQuery(
    { client, pageSize: (await client.send(new ScanCommand({ TableName: "orders" }))).Count },
    { TableName: "orders", KeyConditionExpression: "pk = :pk" },
  );
  for await (const page of pages) console.log(page.Count);
  for await (const page of paginateQuery(
    { client },
    { TableName: "orders", Limit: (await client.send(new ScanCommand({ TableName: "orders" }))).Count },
  )) console.log(page.Count);
  await client.send(new ScanCommand({ TableName: "orders" }));
}
