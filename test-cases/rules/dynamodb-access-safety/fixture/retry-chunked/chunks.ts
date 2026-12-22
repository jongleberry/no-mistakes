import { DynamoDBClient, BatchWriteItemCommand } from "@aws-sdk/client-dynamodb";
import { DynamoDBDocumentClient, BatchWriteCommand } from "@aws-sdk/lib-dynamodb";
import { setTimeout as pause } from "node:timers/promises";

const client = new DynamoDBClient({});
const docClient = DynamoDBDocumentClient.from(client);

export async function keepCollectForOf(chunks) {
  const leftovers = [];
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 5; attempt++) {
      const result = await docClient.send(new BatchWriteCommand({ RequestItems: pending }));
      pending = result.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt * 100);
    }
    if (pending && Object.keys(pending).length > 0) leftovers.push(pending);
  }
  return leftovers;
}

export async function loseFallthroughForOf(chunks) {
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 5; attempt++) {
      const result = await docClient.send(new BatchWriteCommand({ RequestItems: pending }));
      pending = result.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt * 100);
    }
  }
}

export async function keepIndexLoop(chunks) {
  const leftovers = [];
  for (let i = 0; i < chunks.length; i++) {
    let pending = chunks[i];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) leftovers.push(pending);
  }
  return leftovers;
}

export async function loseIndexLoop(chunks) {
  for (let i = 0; i < chunks.length; i++) {
    let pending = chunks[i];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
}

export async function keepWhile(chunks) {
  let idx = 0;
  while (idx < chunks.length) {
    let pending = chunks[idx++];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) return pending;
  }
  return null;
}

export async function loseWhile(chunks) {
  let idx = 0;
  while (idx < chunks.length) {
    let pending = chunks[idx++];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
}

export async function keepDoWhile(chunks) {
  let idx = 0;
  do {
    let pending = chunks[idx];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) throw new Error("exhausted");
  } while (++idx < chunks.length);
}

export async function loseDoWhile(chunks) {
  let idx = 0;
  do {
    let pending = chunks[idx];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  } while (++idx < chunks.length);
}

export async function keepForIn(chunkMap) {
  const leftovers = [];
  for (const key in chunkMap) {
    let pending = chunkMap[key];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) leftovers.push(pending);
  }
  return leftovers;
}

export async function loseForIn(chunkMap) {
  for (const key in chunkMap) {
    let pending = chunkMap[key];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
}

export async function keepEmptyContinueFail(chunks) {
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (!pending || Object.keys(pending).length === 0) continue;
    throw new Error("exhausted");
  }
}

export async function loseContinue(chunks) {
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) continue;
  }
}

export async function loseEmptyContinueFallthrough(chunks) {
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (!pending || Object.keys(pending).length === 0) continue;
  }
}

export async function keepBreak(chunks) {
  let pending;
  for (const chunk of chunks) {
    pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) break;
  }
  return pending;
}

export async function loseBreak(chunks) {
  let pending;
  for (const chunk of chunks) {
    pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) break;
  }
  return null;
}

export async function loseShadowedBreak(chunks) {
  let pending;
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    if (pending && Object.keys(pending).length > 0) break;
  }
  return pending;
}

export async function loseOuterVarFallthrough(chunks) {
  let pending;
  for (const chunk of chunks) {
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

export async function keepLabeledBreak(groups) {
  let pending;
  outer: for (const group of groups) {
    for (const chunk of group) {
      pending = chunk;
      for (let attempt = 0; attempt < 4; attempt++) {
        const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
        pending = out.UnprocessedItems;
        if (!pending || Object.keys(pending).length === 0) break;
        await pause(2 ** attempt);
      }
      if (pending && Object.keys(pending).length > 0) break outer;
    }
  }
  return pending;
}

export async function loseLabeledContinue(groups) {
  outer: for (const group of groups) {
    for (const chunk of group) {
      let pending = chunk;
      for (let attempt = 0; attempt < 4; attempt++) {
        const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
        pending = out.UnprocessedItems;
        if (!pending || Object.keys(pending).length === 0) break;
        await pause(2 ** attempt);
      }
      if (pending && Object.keys(pending).length > 0) continue outer;
    }
  }
}

export async function keepCarryOuter(pending) {
  for (let round = 0; round < 3; round++) {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function loseCarryOuter(pending) {
  for (let round = 0; round < 3; round++) {
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
}

export async function keepTryFinallyBreak(chunks) {
  let pending;
  for (const chunk of chunks) {
    pending = chunk;
    try {
      for (let attempt = 0; attempt < 4; attempt++) {
        const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
        pending = out.UnprocessedItems;
        if (!pending || Object.keys(pending).length === 0) break;
        await pause(2 ** attempt);
      }
      if (pending && Object.keys(pending).length > 0) break;
    } finally {
      console.log("chunk done");
    }
  }
  return pending;
}

export async function loseTryFinallyBreak(chunks) {
  let pending;
  for (const chunk of chunks) {
    pending = chunk;
    try {
      for (let attempt = 0; attempt < 4; attempt++) {
        const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
        pending = out.UnprocessedItems;
        if (!pending || Object.keys(pending).length === 0) break;
        await pause(2 ** attempt);
      }
      if (pending && Object.keys(pending).length > 0) break;
    } finally {
      console.log("chunk done");
    }
  }
  return null;
}

export async function opaqueInLoop(chunks) {
  for (const chunk of chunks) {
    let pending = chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
    deliver(pending);
  }
}

export async function keepMergeArraySpread(chunks) {
  let pending = [];
  for (const chunk of chunks) {
    pending = [...pending, ...chunk];
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepMergeObjectSpread(chunks) {
  let pending = {};
  for (const chunk of chunks) {
    pending = { ...pending, ...chunk };
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepConditionalWrite(chunks) {
  let pending;
  for (const chunk of chunks) {
    if (!pending || Object.keys(pending).length === 0) {
      pending = chunk;
    }
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}

export async function keepNullishAssign(chunks) {
  let pending;
  for (const chunk of chunks) {
    pending ??= chunk;
    for (let attempt = 0; attempt < 4; attempt++) {
      const out = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
      pending = out.UnprocessedItems;
      if (!pending || Object.keys(pending).length === 0) break;
      await pause(2 ** attempt);
    }
  }
  return pending;
}
