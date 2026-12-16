import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";
import { setTimeout as delay } from "node:timers/promises";

const client = new DynamoDBClient({});

export async function restoresSubsetInTest(queue, original, values, verbose) {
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

export async function optionallyRestoresSubsetInTest(queue, original, values, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const value of values) {
      queue = original;
      consume(value);
    }
    if (verbose && (queue = reply.UnprocessedItems)) logRetry();
    await delay(10);
  }
}

export async function childCanContinueOuter(queue, original, values, verbose) {
  retry: for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const value of values) {
      queue = original;
      if (value) continue retry;
    }
    if ((queue = reply.UnprocessedItems) && verbose) logRetry();
    await delay(10);
  }
}

export async function restoresWrongSubset(queue, original, values, verbose) {
  for (let attempt = 0; queue && attempt < 3; attempt++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const value of values) {
      queue = original;
      consume(value);
    }
    if ((queue = reply.UnprocessedKeys) && verbose) logRetry();
    await delay(10);
  }
}
