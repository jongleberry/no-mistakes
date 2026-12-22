import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";

const client = new DynamoDBClient({});

export async function keepThrow(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  throw new Error("items remain");
}

export async function loseThrow(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  return true;
}

export async function keepReject(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  return Promise.reject(new Error("items remain"));
}

export async function loseReject(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  return true;
}

export async function keepGuard(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  if (pending) throw new Error("items remain");
}

export async function loseGuard(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  if (pending) return true;
}

export async function keepGuardReject(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  if (pending) return Promise.reject(new Error("items remain"));
}

export async function loseGuardReject(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  if (pending) return true;
}

export async function keepBlock(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  { throw new Error("items remain"); }
}

export async function loseBlock(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  { return true; }
}

export async function keepTry(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  try { throw new Error("items remain"); } finally { audit(); }
}

export async function loseTry(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  try { return true; } finally { audit(); }
}

export async function keepSwitch(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  switch (status) {
    case "expired":
    default: throw new Error("items remain");
  }
}

export async function loseSwitch(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  switch (status) {
    case "expired":
    default: return true;
  }
}

export async function keepCaught(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  try { throw new Error("items remain"); } catch { throw new Error("items remain"); }
}

export async function loseCaught(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  try { throw new Error("items remain"); } catch { return true; }
}

export async function keepOuter(pending, status) {
  try {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(100);
    }
    throw new Error("items remain");
  } catch { throw new Error("items remain"); }
}

export async function loseOuter(pending, status) {
  try {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(100);
    }
    throw new Error("items remain");
  } catch { return true; }
}

export async function keepDeep(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  try {
    switch (status) { default: { throw new Error("items remain"); } }
  } catch { return Promise.reject(new Error("items remain")); }
}

export async function loseDeep(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  try {
    switch (status) { default: { throw new Error("items remain"); } }
  } catch { return true; }
}

export async function keepBreak(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  switch (status) {
    case "expired": throw new Error("items remain");
    default: break;
  }
  return pending;
}

export async function loseBreak(pending, status) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    if (!pending || Object.keys(pending).length === 0) break;
    await pause(100);
  }
  switch (status) {
    case "expired": return true;
    default: break;
  }
  return pending;
}
