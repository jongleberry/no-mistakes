import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

const BASE_MS = 100;

export async function loseLiteral(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  return true;
}

export async function keepLiteral(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  return pending;
}

export async function loseContainer(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  return { ok: true };
}

export async function keepContainer(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  return pending;
}

export async function loseVariable(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  const status = "ok";
  return status;
}

export async function keepVariable(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  const status = "ok";
  console.log(status);
  return pending;
}

export async function loseLog(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  console.log("done");
}

export async function keepLog(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  console.log("done");
  return pending;
}

export async function loseBranch(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  if (verbose) console.log("done");
}

export async function keepBranch(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  if (verbose) console.log("done");
  return pending;
}

export async function loseConstant(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(BASE_MS * 2 ** attempt);
  }
  return;
}

export async function keepConstant(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(BASE_MS * 2 ** attempt);
  }
  return pending;
}

export async function loseCall(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  const count = Number(verbose);
  return String(count);
}

export async function keepCall(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  const count = Number(verbose);
  console.log(count);
  return pending;
}

export async function loseSplit(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  if (verbose) return true;
  return pending;
}

export async function keepSplit(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  if (verbose) throw new Error("failed");
  return pending;
}

export async function delegate(pending, verbose = false) {
  for (let attempt = 0; attempt < 4; attempt++) {
    const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    pending = out.UnprocessedItems;
    await pause(2 ** attempt);
  }
  const rest = pending;
  return deliver(rest);
}

export async function captured(pending) {
  await run(async () => {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      await pause(2 ** attempt);
    }
    return null;
  });
  return pending;
}
