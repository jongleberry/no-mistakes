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

export async function rebuiltInCallback(items) {
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    Object.keys(items).forEach((t) => delete items[t]);
    Object.entries(r.UnprocessedItems ?? {}).forEach(([t, v]) => { items[t] = v; });
  } while (Object.keys(items).length);
}

export async function rebuiltInCallbackAfterSkip(items, skip) {
  do {
    if (skip()) continue;
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    Object.keys(items).forEach((t) => delete items[t]);
    Object.entries(r.UnprocessedItems ?? {}).forEach(([t, v]) => { items[t] = v; });
  } while (Object.keys(items).length);
}

export async function rebuiltInCallbackOfInnerLoop(items) {
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    for (const t of Object.keys(items)) delete items[t];
    for (const left of [r.UnprocessedItems ?? {}]) {
      Object.entries(left).forEach(([t, v]) => { items[t] = v; });
    }
  } while (Object.keys(items).length);
}

export async function trimmedInCallback(items) {
  let n = 0;
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    items = r.UnprocessedItems;
    n++;
    Object.keys(items ?? {}).forEach((t) => { items[t] = items[t].filter(Boolean); });
    await pause(100 * 2 ** n);
  } while (items && n < 5);
  return items;
}

export async function otherNameInCallback(items) {
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    const left = r.UnprocessedItems;
    [items].forEach((items) => { items = left; });
  } while (Object.keys(items).length);
}

export async function waitsWithJitter(items) {
  let n = 0;
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    items = r.UnprocessedItems;
    n++;
    await pause(Math.random() * 100 * 2 ** n);
  } while (items && n < 5);
  return items;
}

export async function fullBatchClearedAfterSuccess(items) {
  do {
    const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
    if (!r.UnprocessedItems) {
      Object.keys(items).forEach((t) => delete items[t]);
      break;
    }
    await pause(100);
  } while (Object.keys(items).length);
}

export async function rebuiltInFinalizer(items) {
  do {
    let left = {};
    try {
      const r = await client.send(new BatchWriteItemCommand({ RequestItems: items }));
      left = r.UnprocessedItems ?? {};
      if (Object.keys(left).length) continue;
    } finally {
      Object.keys(items).forEach((t) => { items[t] = left[t]; });
    }
    break;
  } while (true);
}
