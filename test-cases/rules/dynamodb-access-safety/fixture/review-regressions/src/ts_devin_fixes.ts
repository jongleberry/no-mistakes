import { BatchGetItemCommand, DynamoDBClient, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function branchReassignsOuterConst(cond: boolean, dynamicTable: string) {
  let table = "orders";
  if (cond) {
    table = dynamicTable;
  }
  await client.send(new ScanCommand({ TableName: table }));

  const shadowed = "orders";
  if (cond) {
    const shadowed = "other";
    const localOnly = "orders";
    void localOnly;
    void shadowed;
  }
  await client.send(
    new QueryCommand({
      TableName: shadowed,
      KeyConditionExpression: "pk = :pk",
    }),
  );
}

export async function forLoopVarNotUndefined(keys: string[], record: Record<string, string>) {
  const outer = "orders";
  for (const key of keys) {
    await client.send(
      new QueryCommand({
        TableName: "orders",
        IndexName: key,
        KeyConditionExpression: "pk = :pk",
      }),
    );
  }
  for (const outer in record) {
    await client.send(
      new QueryCommand({
        TableName: "orders",
        IndexName: outer,
        KeyConditionExpression: "pk = :pk",
      }),
    );
  }
  let assigned = "orders";
  for (assigned of keys) {
    void assigned;
  }
  await client.send(new ScanCommand({ TableName: outer }));
  await client.send(new ScanCommand({ TableName: assigned }));
}

export const arrowBatchReturn = async () =>
  (await client.send(
    new BatchGetItemCommand({
      RequestItems: { orders: { Keys: [{ pk: { S: "1" } }] } },
    }),
  )) as unknown;
