import {
  BatchWriteItemCommand as BWCmd,
  DynamoDBClient,
  paginateQuery,
  PutItemCommand,
  QueryCommand as QCmd,
} from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function boundedPagedQuery(customerId: string, createdAfter: string) {
  const rows = [];
  let ExclusiveStartKey: Record<string, unknown> | undefined;
  const maxPages = 5;
  for (let page = 0; page < maxPages; page++) {
    const res = await client.send(
      new QCmd({
        TableName: "orders",
        IndexName: "by-customer",
        KeyConditionExpression: "customerId = :cid AND createdAt >= :since",
        ExpressionAttributeValues: {
          ":cid": { S: customerId },
          ":since": { S: createdAfter },
        },
        ExclusiveStartKey: ExclusiveStartKey as never,
        Limit: 50,
      }),
    );
    rows.push(...(res.Items ?? []));
    if (!res.LastEvaluatedKey) break;
    ExclusiveStartKey = res.LastEvaluatedKey;
  }
  return rows;
}

export async function singlePageLookup(pk: string) {
  const res = await client.send(
    new QCmd({
      TableName: "orders",
      IndexName: "by-status",
      ConsistentRead: true,
      KeyConditionExpression: "#pk = :pk AND #st = :st",
      ExpressionAttributeNames: { "#pk": "pk", "#st": "status" },
      Limit: 1,
    }),
  );
  return res.Items?.[0] ?? null;
}

export async function batchWriteWithBackoffRetry(tenantId: string, orderPk: string) {
  await client.send(
    new PutItemCommand({
      TableName: "orders",
      Item: { pk: { S: orderPk }, sk: { S: "V1" }, tenantId: { S: tenantId } },
    }),
  );
  await client.send(
    new PutItemCommand({
      TableName: "sessions",
      Item: { pk: { S: orderPk }, expiresAt: { N: "1900000000" } },
    }),
  );

  let pending: Record<string, unknown> | undefined = {
    orders: [{ PutRequest: { Item: { pk: { S: orderPk } } } }],
  };
  for (let attempt = 0; attempt < 3; attempt++) {
    const res = await client.send(
      new BWCmd({
        RequestItems: pending as never,
      }),
    );
    pending = res.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await new Promise((r) => setTimeout(r, 2 ** attempt + Math.random()));
  }
  return pending;
}

export async function boundedPaginatorWithPutInBody(pk: string) {
  let pageCount = 0;
  for await (const page of paginateQuery(
    { client },
    {
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      ExpressionAttributeValues: { ":pk": { S: pk } },
    },
  )) {
    pageCount += 1;
    if (pageCount >= 2) break;
    await client.send(
      new PutItemCommand({
        TableName: "orders",
        Item: { pk: { S: pk }, tenantId: { S: "TENANT#1" } },
      }),
    );
  }
}

export async function singleBatchThrowsOnUnprocessed(pk: string) {
  const res = await client.send(
    new BWCmd({
      RequestItems: {
        orders: [{ PutRequest: { Item: { pk: { S: pk }, tenantId: { S: "TENANT#1" } } } }],
      },
    }),
  );
  if (res.UnprocessedItems && Object.keys(res.UnprocessedItems).length > 0) {
    throw new Error("unprocessed items");
  }
}
