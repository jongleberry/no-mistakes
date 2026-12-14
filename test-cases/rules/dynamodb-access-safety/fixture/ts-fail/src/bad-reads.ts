import {
  DynamoDBClient,
  GetItemCommand,
  QueryCommand,
  ScanCommand,
  paginateQuery,
  paginateScan,
} from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const dynamoHelper = { exec: async (cmd: unknown) => client.send(cmd as never) };

export async function appScan() {
  return client.send(new ScanCommand({ TableName: "orders" }));
}

export async function wrapperScan() {
  return dynamoHelper.exec(new ScanCommand({ TableName: "orders" }));
}

export async function unboundedPaginatorScan() {
  const out = [];
  for await (const page of paginateScan({ client }, { TableName: "orders" })) {
    out.push(...(page.Items ?? []));
  }
  return out;
}

export async function unboundedPaginatorQuery() {
  const out = [];
  for await (const page of paginateQuery(
    { client },
    {
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      ExpressionAttributeValues: { ":pk": { S: "USER#1" } },
    },
  )) {
    out.push(...(page.Items ?? []));
  }
  return out;
}

export async function gsiStrongRead() {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      IndexName: "by-customer",
      ConsistentRead: true,
      KeyConditionExpression: "customerId = :c",
    }),
  );
}

export async function invalidIndex() {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      IndexName: "missing-idx",
      KeyConditionExpression: "pk = :b",
    }),
  );
}

export async function invalidKeyCondition() {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "bogus = :b",
      Limit: 1,
    }),
  );
}

export async function droppedContinuationToken() {
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
    }),
  );
  return res.Items ?? [];
}

export async function postReadFilterJs() {
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk AND sk >= :sk",
      Limit: 25,
    }),
  );
  const rows = (res.Items ?? []).filter((item) => Boolean(item.pk));
  return { rows, next: res.LastEvaluatedKey };
}

export async function queryFilterWithoutSortKey() {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "pk = :pk",
      FilterExpression: "amount > :min",
      Limit: 25,
    }),
  );
}

export async function perRowReadLoop(ids: string[]) {
  const out = [];
  for (const id of ids) {
    const res = await client.send(
      new GetItemCommand({
        TableName: "orders",
        Key: { pk: { S: id } },
      }),
    );
    out.push(res.Item);
  }
  return out;
}
