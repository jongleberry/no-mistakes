import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function retriesAtOnce(items) {
  let n = 0;
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    items = r.UnprocessedItems;
    n++;
  } while (items && n < 5);
  return items;
}

export async function waitsBetweenTries(items) {
  let n = 0;
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    items = r.UnprocessedItems;
    n++;
    await pause(100 * 2 ** n);
  } while (items && n < 5);
  return items;
}

export async function noLimit(items) {
  let n = 0;
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    items = r.UnprocessedItems;
    n++;
    await pause(100 * 2 ** n);
  } while (items);
  return n;
}
