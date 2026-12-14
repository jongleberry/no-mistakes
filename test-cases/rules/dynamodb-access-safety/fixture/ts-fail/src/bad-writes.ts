import {
  BatchGetItemCommand,
  BatchWriteItemCommand,
  DynamoDBClient,
  PutItemCommand,
  TransactWriteItemsCommand,
} from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function oversizedBatchWrite() {
  return client.send(
    new BatchWriteItemCommand({
      RequestItems: {
        orders: [
          { PutRequest: { Item: { pk: { S: "1" } } } },
          { PutRequest: { Item: { pk: { S: "2" } } } },
          { PutRequest: { Item: { pk: { S: "3" } } } },
          { PutRequest: { Item: { pk: { S: "4" } } } },
          { PutRequest: { Item: { pk: { S: "5" } } } },
          { PutRequest: { Item: { pk: { S: "6" } } } },
          { PutRequest: { Item: { pk: { S: "7" } } } },
          { PutRequest: { Item: { pk: { S: "8" } } } },
          { PutRequest: { Item: { pk: { S: "9" } } } },
          { PutRequest: { Item: { pk: { S: "10" } } } },
          { PutRequest: { Item: { pk: { S: "11" } } } },
          { PutRequest: { Item: { pk: { S: "12" } } } },
          { PutRequest: { Item: { pk: { S: "13" } } } },
          { PutRequest: { Item: { pk: { S: "14" } } } },
          { PutRequest: { Item: { pk: { S: "15" } } } },
          { PutRequest: { Item: { pk: { S: "16" } } } },
          { PutRequest: { Item: { pk: { S: "17" } } } },
          { PutRequest: { Item: { pk: { S: "18" } } } },
          { PutRequest: { Item: { pk: { S: "19" } } } },
          { PutRequest: { Item: { pk: { S: "20" } } } },
          { PutRequest: { Item: { pk: { S: "21" } } } },
          { PutRequest: { Item: { pk: { S: "22" } } } },
          { PutRequest: { Item: { pk: { S: "23" } } } },
          { PutRequest: { Item: { pk: { S: "24" } } } },
          { PutRequest: { Item: { pk: { S: "25" } } } },
          { PutRequest: { Item: { pk: { S: "26" } } } },
        ],
      },
    }),
  );
}

export async function discardedBatchGet() {
  await client.send(
    new BatchGetItemCommand({
      RequestItems: {
        orders: { Keys: [{ pk: { S: "1" } }, { pk: { S: "2" } }] },
      },
    }),
  );
}

export async function duplicateAndMissingPolicies() {
  await client.send(
    new TransactWriteItemsCommand({
      TransactItems: [
        {
          Put: {
            TableName: "orders",
            Item: { pk: { S: "ORD#1" }, sk: { S: "V1" }, tenantId: { S: "TENANT#1" } },
          },
        },
        {
          Update: {
            TableName: "orders",
            Key: { pk: { S: "ORD#1" }, sk: { S: "V1" }, tenantId: { S: "TENANT#1" } },
          },
        },
      ],
    }),
  );

  await client.send(
    new PutItemCommand({
      TableName: "orders",
      Item: { pk: { S: "GLOBAL" }, sk: { S: "CFG" } },
    }),
  );

  await client.send(
    new PutItemCommand({
      TableName: "sessions",
      Item: { pk: { S: "SESS#1" } },
    }),
  );
}

export async function retriedBatchIssues() {
  while (true) {
    const resp = await client.send(
      new BatchWriteItemCommand({
        RequestItems: {
          orders: [{ PutRequest: { Item: { pk: { S: "C" } } } }],
        },
      }),
    );
    if (!resp.UnprocessedItems || Object.keys(resp.UnprocessedItems).length === 0) {
      break;
    }
  }

  let pending: Record<string, unknown> | undefined = {
    orders: [{ PutRequest: { Item: { pk: { S: "D" } } } }],
  };
  for (let attempt = 0; attempt < 3; attempt++) {
    const res = await client.send(
      new BatchWriteItemCommand({
        RequestItems: pending as never,
      }),
    );
    pending = res.UnprocessedItems;
    if (!pending) break;
  }
}
