import {
  BatchWriteItemCommand,
  DynamoDBClient,
  paginateQuery,
  UpdateItemCommand,
} from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function batchDirectReturn() {
  return client.send(
    new BatchWriteItemCommand({
      RequestItems: {
        orders: [{ PutRequest: { Item: { pk: { S: "P1" } } } }],
      },
    }),
  );
}

export async function batchLoggedNotReturned() {
  const res = await client.send(
    new BatchWriteItemCommand({
      RequestItems: {
        orders: [{ PutRequest: { Item: { pk: { S: "P2" } } } }],
      },
    }),
  );
  console.log(res.UnprocessedItems);
  return [];
}

export async function namedUnboundedPaginator() {
  const pages = paginateQuery(
    { client },
    {
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
    },
  );
  const items = [];
  for await (const page of pages) {
    items.push(...(page.Items ?? []));
  }
  return items;
}

export async function wrongTenantAndUpdateMissingTenant() {
  await client.send(
    new UpdateItemCommand({
      TableName: "orders",
      Key: { pk: { S: "TENANT#1" } },
    }),
  );
  await client.send(
    new UpdateItemCommand({
      TableName: "orders",
      Key: { pk: { S: "ORD#2" }, tenantId: { S: "WRONG#2" } },
    }),
  );
}
