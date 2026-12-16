import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";

const client = new DynamoDBClient({});

function replaceLeftovers(reply, original) {
  reply.UnprocessedItems = original;
}

export async function helperCanReplaceLeftovers(queue, originals, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const batch of originals) replaceLeftovers(reply, batch);
    if ((queue = reply.UnprocessedItems) && verbose) logRetry();
    await delay(10);
  }
}

export async function childConsumesOnlyTheIterationValue(queue, original, values, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const value of values) {
      queue = original;
      consume(value);
    }
    if ((queue = reply.UnprocessedItems) && verbose) logRetry();
    await delay(10);
  }
}

export async function helperClosesOverReply(queue, originals, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const replace = (batch) => {
      reply.UnprocessedItems = batch;
    };
    for (const batch of originals) replace(batch);
    if ((queue = reply.UnprocessedItems) && verbose) logRetry();
    await delay(10);
  }
}

export async function iterationValueAliasesReply(queue, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    const aliases = [reply];
    for (const alias of aliases) replaceFromSavedRequest(alias);
    if ((queue = reply.UnprocessedItems) && verbose) logRetry();
    await delay(10);
  }
}

export async function assignmentOnlyChild(queue, values, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (let value of values) queue = value;
    if ((queue = reply.UnprocessedItems) && verbose) logRetry();
    await delay(10);
  }
}

export async function mutableItemCanExposeReply(queue, values, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (let value of values) {
      value = reply;
      replaceFromSavedRequest(value);
    }
    if ((queue = reply.UnprocessedItems) && verbose) logRetry();
    await delay(10);
  }
}
