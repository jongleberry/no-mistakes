import {
  DynamoDBClient,
  QueryCommand,
  TransactWriteItemsCommand,
} from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function dynamicIndexGsiQuery(dynamicIndex: string) {
  const res = await client.send(
    new QueryCommand({
      TableName: "orders",
      IndexName: dynamicIndex,
      KeyConditionExpression: "customerId = :c AND createdAt >= :since",
      FilterExpression: "total > :t",
      Limit: 10,
    }),
  );
  return { items: res.Items, next: res.LastEvaluatedKey };
}

export async function missingIndexStillValidatesBaseKey() {
  return client.send(
    new QueryCommand({
      TableName: "orders",
      KeyConditionExpression: "customerId = :c",
      Limit: 1,
    }),
  );
}

export async function distinctWhitespaceTxKeys(dynA: string, dynB: string) {
  await client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        { Put: { TableName: "orders", Item: { pk: { S: "a b" } } } },
        { Put: { TableName: "orders", Item: { pk: { S: "ab" } } } },
      ],
    }),
  );

  await client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        { Update: { TableName: "orders", Key: { pk: { S: dynA } } } },
        { Delete: { TableName: "orders", Key: { pk: { S: dynB } } } },
      ],
    }),
  );

  await client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        { Put: { TableName: "orders", Item: { pk: { S: "same" }, sk: { S: "1" } } } },
        { Delete: { TableName: "orders", Key: { sk: { S: "1" }, pk: { S: "same" } } } },
      ],
    }),
  );
}

export async function undefinedIndexValidatesBaseKey(dynIdx: string) {
  await client.send(
    new QueryCommand({
      TableName: "orders",
      IndexName: undefined,
      KeyConditionExpression: "customerId = :c",
      Limit: 1,
    }),
  );

  const f = (undefined: string) =>
    client.send(
      new QueryCommand({
        TableName: "orders",
        IndexName: undefined,
        KeyConditionExpression: "customerId = :c AND createdAt >= :since",
        Limit: 1,
      }),
    );
  return f(dynIdx);
}
