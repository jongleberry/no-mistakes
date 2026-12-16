import { DynamoDBClient, QueryCommand, BatchWriteItemCommand, paginateQuery } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function pages() {
  for await (const page of paginateQuery({ client }, { TableName: "orders", KeyConditionExpression: "pk = :pk" })) {
    for (let i = 0; i < 2; i++) consume(page, i);
  }
  let pages = 0;
  for await (const page of paginateQuery({ client }, { TableName: "orders", KeyConditionExpression: "pk = :pk" })) {
    consume(page);
    if (++pages >= 3) break;
  }
}

export async function queries() {
  const first = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  consume(first.Items, first.LastEvaluatedKey);
  const second = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
  return second.Items;
}

export async function batches(queue, original) {
  while (queue) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (let i = 0; i < 3; i++) consume(i);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await sleep(10);
  }
  while (original) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: original }));
    consume(reply.UnprocessedItems);
  }
}

export async function separateBatches(a, b) {
  const first = await client.send(new BatchWriteItemCommand({ RequestItems: a }));
  consume(first.UnprocessedItems);
  await client.send(new BatchWriteItemCommand({ RequestItems: b }));
}
