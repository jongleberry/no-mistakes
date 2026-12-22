import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function keepLinear(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(50 * (attempt + 1));
  }
  return pending;
}

export async function loseLinear(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(50 * (attempt + 1));
  }
}

export async function keepScaled(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100 * 2 ** attempt);
  }
  return pending;
}

export async function loseScaled(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100 * 2 ** attempt);
  }
}

export async function keepJitter(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(2 ** attempt + Math.random() * 100);
  }
  return pending;
}

export async function loseJitter(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(2 ** attempt + Math.random() * 100);
  }
}

export async function keepNested(pending) {
  if (pending) {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function loseNested(pending) {
  if (pending) {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
}

export async function keepTry(pending) {
  try {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  } catch (error) { throw error; }
  return pending;
}

export async function loseTry(pending) {
  try {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  } catch (error) { throw error; }
}

export async function keepWhile(pending) {
  let attempt = 0;
  while (attempt++ < 4) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100 * 2 ** attempt);
  }
  return pending;
}

export async function loseWhile(pending) {
  let attempt = 0;
  while (attempt++ < 4) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100 * 2 ** attempt);
  }
}

export async function keepDo(pending) {
  let attempt = 0;
  do {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100 * 2 ** attempt);
  } while (++attempt < 4);
  return pending;
}

export async function loseDo(pending) {
  let attempt = 0;
  do {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100 * 2 ** attempt);
  } while (++attempt < 4);
}

export async function keepLabel(pending) {
  retry: for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(2 ** attempt);
  }
  return pending;
}

export async function loseLabel(pending) {
  retry: for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(2 ** attempt);
  }
}
