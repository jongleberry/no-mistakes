import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function dropped(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  return;
}

export async function returned(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  return pending;
}

export async function unknownDelay(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(delay);
  }
  return pending;
}

export async function lateReturn(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt + Math.random());
  }
  const completed = true;
  return pending;
}

export async function checked(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  const completed = true;
  if (pending && Object.keys(pending).length > 0) throw new Error("incomplete");
}

export async function otherCounter(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** delay);
  }
  return pending;
}

export async function opaque(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  deliver(pending);
}

export async function unknownJitter(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt + delay);
  }
  return pending;
}

export async function fallthrough(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }

}

export async function forward(pending, delay) {
  let out;
  for (let attempt = 0; attempt < 4; attempt++) {
    out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  const done = true;
  return out;
}

export async function guardReturn(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  if (pending) return pending;
}

export async function guardOpaque(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  if (pending) deliver(pending);
}

export async function otherRandom(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt + delay());
  }
  return pending;
}

export async function zeroStart(pending, delay) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(attempt * 2);
  }
  return pending;
}
