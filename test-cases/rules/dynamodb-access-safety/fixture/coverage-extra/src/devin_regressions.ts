import {
  BatchWriteItemCommand,
  DeleteItemCommand,
  DynamoDBClient,
  paginateQuery,
  paginateScan,
  QueryCommand,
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
  const _res = await client.send(
    new BatchWriteItemCommand({
      RequestItems: {
        orders: [{ PutRequest: { Item: { pk: { S: "P2" } } } }],
      },
    }),
  );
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

export async function shadowedScanPaginatorFirst() {
  const pages = paginateScan({ client }, { TableName: "orders", Limit: 10 });
  return pages;
}

export async function callAllowedScanFactory() {
  return shadowedScanPaginatorFirst();
}

export async function shadowedQueryPaginatorSecond() {
  const pages = paginateQuery(
    { client },
    { TableName: "orders", KeyConditionExpression: "pk = :pk", Limit: 10 },
  );
  return pages;
}

export async function wrongTenantAndUpdateMissingTenant() {
  await client.send(
    new UpdateItemCommand({
      TableName: "orders",
      Key: { pk: { S: "ORD#1" }, sk: { S: "V1" } },
      ConditionExpression: "tenantId = :tenant",
    }),
  );
  await client.send(
    new UpdateItemCommand({
      TableName: "tenant_records",
      Key: { sk: { S: "V1" } },
    }),
  );
  await client.send(
    new DeleteItemCommand({
      TableName: "unlisted_table",
      Key: { sk: { S: "1" } },
    }),
  );
  await client.send(
    new UpdateItemCommand({
      TableName: "orders",
      Key: { pk: { S: "ORD#2" }, tenantId: { S: "WRONG#2" } },
    }),
  );
}

export async function scopedLimitFirst(pk: string) {
  const limit = 1;
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      Limit: limit,
    }),
  );
  return res.Items?.[0] ?? null;
}

export async function scopedLimitParamSecond(limit: number, ..._extra: string[]) {
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      Limit: limit,
    }),
  );
  return res.Items ?? [];
}
