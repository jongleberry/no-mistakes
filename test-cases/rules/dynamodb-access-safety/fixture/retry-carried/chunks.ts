import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";

const client = new DynamoDBClient({});

export async function loseLast(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = pending;
  }
}

export async function loseLastCopy(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = { ...pending };
  }
  return last;
}

export async function loseLastAfterContinue(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (!pending) continue;
    last = pending;
  }
}

export async function keepConcat(chunks) {
  let failed = [];
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) failed = failed.concat(pending.orders);
  }
  return failed;
}

export async function keepSpread(chunks) {
  let failed = [];
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) failed = [...failed, ...pending.orders];
  }
  return failed;
}

export async function keepLastThenBreak(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) {
      last = pending;
      break;
    }
  }
  return last;
}

export async function keepLastThenThrow(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) {
      last = pending;
      throw new Error(JSON.stringify(last));
    }
  }
}

export async function keepLastCheckedAfter(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = pending;
  }
  if (last !== undefined) throw new Error("exhausted");
}

export async function keepLastPushed(chunks) {
  let last;
  const saved = [];
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) {
      last = pending;
      saved.push(last);
    }
  }
  return saved;
}

export async function keepSlotIntoNextChunk(chunks) {
  let carry = {};
  for (const chunk of chunks) {
    let pending = { ...carry, ...chunk };
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    carry = pending;
  }
  return carry;
}

export async function keepFirstOrPush(chunks) {
  let first;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) {
      if (!first) first = pending;
      else first.orders.push(...pending.orders);
    }
  }
  return first;
}

export async function keepFirstOnly(chunks) {
  let first;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0 && !first) first = pending;
  }
  return first;
}

export async function keepKeyed(chunks) {
  const failed = {};
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) failed[chunk.id] = pending;
  }
  return failed;
}

export async function keepFieldUntracked(chunks) {
  const result = {};
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) result.last = pending;
  }
  return result.last;
}

export async function opaqueLastWrapped(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = wrap(pending);
  }
}

export async function keepFirstOrLog(chunks) {
  let first;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) {
      if (!first) first = pending;
      else audit(pending);
    }
  }
  return first;
}

export async function loseLastComputed(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = pending["t"];
  }
  return last;
}

export async function loseLastSpreadArray(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = [...pending.t];
  }
  return last;
}

export async function loseLastClone(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = structuredClone(pending);
  }
  return last;
}

export async function loseLastSlice(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = pending.t.slice();
  }
  return last;
}

export async function keepLastWhileAfter(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = pending;
  }
  while (last) last = drain(last);
}

export async function keepLastTernaryAfter(chunks) {
  let last;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) last = pending;
  }
  return last ? "failed" : "ok";
}

export async function keepMergedTemp(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = { ...pending, ...chunk };
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepTwoTemps(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const first = pending;
    const second = structuredClone(first);
    pending = second;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepConcatTemp(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = chunk.concat(pending);
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepAssignTemp(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = {};
    Object.assign(merged, pending, chunk);
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepPushLoop(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = [];
    for (const item of pending) merged.push(item);
    for (const item of chunk) merged.push(item);
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepForEachLoop(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = { ...chunk };
    Object.entries(pending).forEach(([table, items]) => {
      merged[table] = items;
    });
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepConditionalMerge(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    let merged = chunk;
    if (pending) merged = { ...pending, ...chunk };
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function opaqueHelperMerge(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = combine(pending, chunk);
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepWhileMerge(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = [...chunk];
    while (pending.length) merged.push(pending.pop());
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepTryMerge(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    let merged = chunk;
    try {
      merged = { ...pending, ...chunk };
    } catch (error) {
      audit(error);
    }
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepSwitchMerge(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    let merged = chunk;
    switch (chunk.length) {
      case 0:
        merged = pending;
        break;
      default:
        merged = { ...pending, ...chunk };
    }
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function loseHelperMutates(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    mergeInto(chunk, pending);
    pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function loseCountOnly(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const size = Object.keys(pending).length;
    pending = chunk.slice(0, size);
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function loseTempOverwritten(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    let merged = { ...pending };
    merged = { ...chunk };
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepMemberMerge(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = {};
    merged.t = pending;
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepSpreadPush(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = [];
    merged.push(...pending);
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepUnshiftLoop(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = [...chunk];
    for (const index in pending) merged.unshift(pending[index]);
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepClassicLoop(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    const merged = [...chunk];
    for (let i = 0; i < pending.length; i++) merged.push(pending[i]);
    pending = merged;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepQueue(queue) {
  while (queue.length) {
    const rest = queue.slice(25);
    let pending = { t: queue.slice(0, 25) };
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    queue = [...rest, ...(pending.t ?? [])];
  }
}

export async function keepQueueLength(queue) {
  while (queue.length > 0) {
    const rest = queue.slice(25);
    let pending = { t: queue.slice(0, 25) };
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    queue = pending.t ?? [];
  }
}
