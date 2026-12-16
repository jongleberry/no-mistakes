import { DynamoDBClient, QueryCommand, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const query = new QueryCommand({
  TableName: "orders",
  KeyConditionExpression: "pk = :pk",
  ExpressionAttributeValues: { ":pk": { S: "order-1" } },
});

export async function summary(summaryOnly) {
  const page = await client.send(query);
  if (summaryOnly) {
    delete page.LastEvaluatedKey;
    return { count: page.Count };
  }
  consume(page.Items);
  return page;
}

export async function normalized() {
  const page = await client.send(query);
  page.LastEvaluatedKey = normalizeKey(page.LastEvaluatedKey);
  return page.Items;
}

export async function overwritten() {
  const page = await client.send(query);
  page.LastEvaluatedKey = undefined;
  consume(page.Items);
  return page;
}

export async function deleted(flag) {
  const page = await client.send(query);
  if (flag) delete page.LastEvaluatedKey;
  consume(page.Items);
  return page;
}

export async function metadata(input) {
  const result = await client.send(new BatchWriteItemCommand(input));
  const key = "ConsumedCapacity";
  delete result[key];
  return result;
}

export async function lost(input) {
  const result = await client.send(new BatchWriteItemCommand(input));
  delete result.UnprocessedItems;
  return result;
}

export async function uncertain(input, key) {
  const result = await client.send(new BatchWriteItemCommand(input));
  delete result[key];
  return result;
}

export async function unrelatedField(input) {
  const result = await client.send(new BatchWriteItemCommand(input));
  const key = "LastEvaluatedKey";
  delete result[key];
  return { result };
}

export async function removedBeforeRead() {
  const page = await client.send(query);
  page["LastEvaluatedKey"] = undefined;
  consume(page.LastEvaluatedKey);
  return page.Items;
}

export async function oppositeArm(summaryOnly) {
  const page = await client.send(query);
  if (summaryOnly) {
    delete page.LastEvaluatedKey;
  } else {
    consume(page.Items);
    return page;
  }
  return { count: page.Count };
}

const metadataKey = "ConsumedCapacity";
export async function defaulted(input) {
  const result = await client.send(new BatchWriteItemCommand(input));
  result.UnprocessedItems ??= {};
  return result;
}

export const sharedMetadata = async (input) => {
  const result = await client.send(new BatchWriteItemCommand(input));
  delete result[metadataKey];
  return result;
};

export async function shadowed(input, metadataKey) {
  const result = await client.send(new BatchWriteItemCommand(input));
  delete result[metadataKey];
  return result;
}

export async function joined(flag) {
  const page = await client.send(query);
  if (flag) consume(page.Count);
  else delete page.LastEvaluatedKey;
  consume(page.Items);
  return page;
}

export async function stripped(strip) {
  const page = await client.send(query);
  if (strip) delete page.LastEvaluatedKey;
  else return { items: page.Items, cursor: page.LastEvaluatedKey };
  return page;
}

export async function consumed(strip) {
  const page = await client.send(query);
  if (strip) {
    consume(page.LastEvaluatedKey);
    delete page.LastEvaluatedKey;
  } else {
    return { items: page.Items, cursor: page.LastEvaluatedKey };
  }
  return page;
}

export async function partialRead(flag) {
  const page = await client.send(query);
  if (flag) consume(page.LastEvaluatedKey);
  delete page.LastEvaluatedKey;
  return page.Items;
}

export async function retryAll(orders) {
  while (true) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: { orders } }));
    if (Object.keys(result.UnprocessedItems ?? {}).length) continue;
    delete result.UnprocessedItems;
    return result;
  }
}

export async function detached() {
  const page = await client.send(query);
  const { LastEvaluatedKey: cursor } = page;
  delete page.LastEvaluatedKey;
  return { page, cursor };
}

export async function publishPage(publish) {
  const page = await client.send(query);
  if (publish) emit(page.Items, page.LastEvaluatedKey);
  delete page.LastEvaluatedKey;
  return page.Count;
}
