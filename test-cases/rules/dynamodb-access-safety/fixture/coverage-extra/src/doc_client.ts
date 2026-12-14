import { DynamoDBDocumentClient } from "@aws-sdk/lib-dynamodb";
import { BatchGetItemCommand, DynamoDBClient, QueryCommand, TransactGetItemsCommand } from "@aws-sdk/client-dynamodb";

const raw = new DynamoDBClient({});
const doc = DynamoDBDocumentClient.from(raw);
const myDynamoWrapper = async (cmd: unknown) => raw.send(cmd as never);
async function execTopScan(input: Record<string, unknown>) {
  return raw.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :p", Limit: 1, ...(input as object) }));
}

export async function docMethods(pk: string) {
  await doc.scan({ TableName: "orders" });
  const qRes = await doc.query({
    TableName: `orders`,
    KeyConditionExpression: "#pk = :pk AND #sk BETWEEN :a AND :b",
    ExpressionAttributeNames: { "#pk": "pk", "#sk": "sk" },
    Limit: 10,
  });
  await doc.get({ TableName: "orders", Key: { pk: { S: pk } } });
  await doc.put({ TableName: "orders", Item: { pk: { S: pk } } });
  await doc.update({ TableName: "orders", Key: { pk: { S: pk } } });
  await doc.delete({ TableName: "orders", Key: { pk: { S: pk } } });
  const bg = await doc.batchGet({ RequestItems: { orders: { Keys: [{ pk: { S: pk } }] } } });
  const bw = await doc.batchWrite({ RequestItems: { orders: [{ PutRequest: { Item: { pk: { S: pk } } } }] } });
  await doc.transactWrite({
    TransactItems: [{ Put: { TableName: "orders", Item: { pk: { S: "X" } } } }],
  });
  await doc.transactGet({
    TransactItems: [{ Get: { TableName: "orders", Key: { pk: { S: "X" } } } }],
  });

  const savedCmd = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
  await raw.send(savedCmd);

  const tg = new TransactGetItemsCommand({
    TransactItems: [{ Get: { TableName: "orders", Key: { pk: { S: "Y" } } } }],
  });
  await raw.send(tg);

  const spreadBatch = new BatchGetItemCommand({
    RequestItems: { ...({ orders: { Keys: [] } } as Record<string, never>) },
  });
  await raw.send(spreadBatch);

  const dynKeyEntry = { Keys: [{ pk: { S: "Z" } }] };
  await doc.batchGet({ RequestItems: { orders: dynKeyEntry as never } });
  await doc.batchGet({ RequestItems: { orders: "not-object" as never } });
  await doc.transactWrite({
    TransactItems: [
      "invalid-entry" as never,
      { OtherOp: {} } as never,
      { Delete: { TableName: "orders", Key: { pk: { S: "X" } } } },
      { Delete: "invalid" as never },
    ],
  });

  const myDynamoWrapper = async (cmd: unknown) => raw.send(cmd as never);
  await myDynamoWrapper(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :p", Limit: 1 }));
  await myDynamoWrapper({ TableName: "orders" });
  await execTopScan({});
  await Promise.all(
    [pk].map((id) => doc.get({ TableName: "orders", Key: { pk: { S: id }, tenantId: { S: "TENANT#1" } } })),
  );

  return { qRes, bg, bw };
}
