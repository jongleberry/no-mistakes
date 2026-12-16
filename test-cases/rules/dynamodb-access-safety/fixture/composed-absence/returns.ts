import { BatchWriteItemCommand, DynamoDBClient } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

export async function returnsUnlessAbsent(pending) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    if (result.UnprocessedItems === undefined || result.UnprocessedItems === null) return;
    return result;
  }
}

export async function mayReturnEarlyWithLeftovers(pending, forceExit) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    if (result.UnprocessedItems === undefined || forceExit) return;
    return result;
  }
}

export async function returnsOnlyWhenAbsentAndAllowed(pending, allowExit) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    if ((result.UnprocessedItems === undefined || false) && allowExit) return;
    return result;
  }
}

export async function returnsUnlessBothPresenceTestsPass(pending) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    if (result.UnprocessedItems !== undefined && result.UnprocessedItems !== null) return result;
    return;
  }
}

export async function checksDifferentFields(pending) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    if (result.UnprocessedItems === undefined || result.UnprocessedKeys === null) return;
    return result;
  }
}

export async function mayRestoreLeftoversAfterTesting(pending) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    if (result.UnprocessedItems === undefined && (result.UnprocessedItems = pending)) return;
    return result;
  }
}

export async function wrongFieldAliasDoesNotProveAbsence(pending, allowExit) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    const keys = result.UnprocessedKeys;
    if (!keys && allowExit) return;
    return result;
  }
}

export async function itemsAliasProvesAbsence(pending, allowExit) {
  for (let attempt = 0; attempt < 1; attempt++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: pending }));
    const items = result.UnprocessedItems;
    if (!items && allowExit) return;
    return result;
  }
}
