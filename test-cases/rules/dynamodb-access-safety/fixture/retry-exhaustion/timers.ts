import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";

const client = new DynamoDBClient({});

export async function keepOneBased(pending) {
  for (let attempt = 1; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(2 ** attempt * 100);
  }
  return pending;
}

export async function loseOneBased(pending) {
  for (let attempt = 1; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(2 ** attempt * 100);
  }
}

export async function keepCapped(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(Math.min(5000, 100 * 2 ** attempt));
  }
  return pending;
}

export async function loseCapped(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(Math.min(5000, 100 * 2 ** attempt));
  }
}

export async function keepPower(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(Math.pow(2, attempt) * 100);
  }
  return pending;
}

export async function losePower(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(Math.pow(2, attempt) * 100);
  }
}

export async function keepLocal(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    const delay = 100 * 2 ** attempt;
    await pause(delay);
  }
  return pending;
}

export async function loseLocal(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    const delay = 100 * 2 ** attempt;
    await pause(delay);
  }
}

export async function keepConfigured(pending, config) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(config.baseDelay);
  }
  return pending;
}

export async function loseConfigured(pending, config) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(config.baseDelay);
  }
}

export async function keepZero(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(0);
  }
  return pending;
}

export async function loseZero(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(0);
  }
}

export async function keepOmitted(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause();
  }
  return pending;
}

export async function loseOmitted(pending) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause();
  }
}
