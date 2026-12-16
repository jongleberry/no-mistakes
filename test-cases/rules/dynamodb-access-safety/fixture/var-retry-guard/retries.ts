import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";

const client = new DynamoDBClient({});

export async function guardedFunctionScopedVar(original) {
  if (original) {
    var queue = original;
  }
  var queue;
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    if (paused(attempt)) continue;
    await delay(10);
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const leftovers = reply.UnprocessedItems;
    queue && (queue = leftovers);
  }
}

export async function guardedVarWithShadowedWrite(original) {
  var queue = original;
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    if (paused(attempt)) continue;
    await delay(10);
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    {
      let queue;
      queue && (queue = reply.UnprocessedItems);
    }
  }
}

export async function reassignedVarBeforeGuard(original) {
  var queue = original;
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    if (paused(attempt)) continue;
    await delay(10);
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = undefined;
    queue && (queue = reply.UnprocessedItems);
  }
}

export async function capturedVarMayChange(original) {
  var queue = original;
  register(() => {
    queue = undefined;
  });
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    if (paused(attempt)) continue;
    await delay(10);
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue && (queue = reply.UnprocessedItems);
  }
}
