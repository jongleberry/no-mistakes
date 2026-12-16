import { DynamoDBClient, BatchWriteItemCommand, QueryCommand } from "@aws-sdk/client-dynamodb";
import { setTimeout as pause } from "node:timers/promises";
const client = new DynamoDBClient({});

export async function retry(original, items) {
  var queue = original;
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (const item of items) queue = original;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (const key in items) queue = original;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (let i = 0; i < items.length; i++) queue = original;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    while (more()) queue = original;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (const item of []) queue = original;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (const item of [1]) queue = original;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const item of [1]) { const pending = reply.UnprocessedItems; queue = pending; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const item of [1]) { const pending = reply.UnprocessedItems; if (skip()) break; queue = pending; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const item of [1]) { let pending = reply.UnprocessedItems; pending = original; queue = pending; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const item of items) { const pending = reply.UnprocessedItems; queue = pending; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    var queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    { let queue = reply.UnprocessedItems; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    await pause(10);
    try { continue; } finally { queue = reply.UnprocessedItems; }
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    await pause(10);
    try { queue = reply.UnprocessedItems; continue; } finally { queue = original; }
  }
  for (let n = 0; n < 3; n++) {
    if (paused()) { continue; }
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    if (paused()) { await pause(10); continue; }
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
  }
}

export async function paths(queue, original, items) {
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (skip()) continue;
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const item of items) queue = original;
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    if (stop()) { queue = original; break; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    for (const item of [1]) {
      queue = reply.UnprocessedItems;
      if (stop()) { queue = original; break; }
    }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    for (const item of items) queue = original;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    for (const item of items) queue = original;
    switch (state()) {
      case "retry": queue = reply.UnprocessedItems;
    }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    await pause(10);
    try { log(reply); } finally {
      if (skip()) continue;
      queue = reply.UnprocessedItems;
    }
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    await pause(10);
    try { if (ready()) queue = reply.UnprocessedItems; } finally {
      if (skip()) continue;
      queue = reply.UnprocessedItems;
    }
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (ready()) queue = reply.UnprocessedItems;
    else queue = original;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (stop()) break;
    else queue = reply.UnprocessedItems;
  }
  while (ready()) {
    if (skip()) {
      const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = reply.UnprocessedItems;
    }
  }
  for (let n = 0; n < 3; n++) {
    if (skip()) queue = original;
    else {
      const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = reply.UnprocessedItems;
    }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    if (ready()) {
      const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = reply.UnprocessedItems;
    } else { await pause(10); continue; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    if (stop()) throw new Error("cancelled");
    else queue = reply.UnprocessedItems;
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    try {
      if (stop()) throw new Error("caught");
      else queue = reply.UnprocessedItems;
    } catch { queue = original; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    if (ready()) {
      const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = reply.UnprocessedItems;
    } else { queue = original; await pause(10); continue; }
    await pause(10);
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    try { continue; } finally { queue = reply.UnprocessedItems; }
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    try { queue = reply.UnprocessedItems; continue; } finally { queue = original; }
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    let source = reply;
    try { source = { ...reply, UnprocessedItems: original }; continue; }
    finally { queue = source.UnprocessedItems; }
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    reply.$metadata = {};
    queue = reply.UnprocessedItems;
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    reply.UnprocessedItems = original;
    queue = reply.UnprocessedItems;
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    let source = reply;
    try { if (ready()) continue; source = { UnprocessedItems: original }; }
    finally { queue = source.UnprocessedItems; }
    break;
  }
}

export async function restoreEntries() {
  let queue = buildBatch();
  const original = queue;
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    try { queue = reply.UnprocessedItems; }
    finally { if (queue) queue.orders = original.orders; }
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    if (!queue?.["orders"]?.length) break;
    queue["orders"] = [...queue["orders"]];
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    if (paused()) continue;
    const reply = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = reply.UnprocessedItems;
    if (!queue?.["orders"]?.length) break;
    queue["orders"] = [...original["orders"]];
  }
}

export async function pages(cursor, original) {
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    try { continue; } finally { cursor = page.LastEvaluatedKey; }
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    try { cursor = page.LastEvaluatedKey; continue; } finally { cursor = original; }
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    cursor["sk"] = { ...cursor["sk"] };
  }
}

export async function partitions(cursor, customers) {
  for (let n = 0; n < 3; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    cursor.sk = { ...cursor.sk };
  }
  for (let n = 0; n < 3; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: customers[n] } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    cursor.pk = { S: customers[n + 1] };
  }
  for (let n = 0; n < 3; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: customers[n] } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    try { continue; } finally { cursor.pk = { S: customers[n + 1] }; }
  }
}

export async function cursorCopies(cursor, fallback, key) {
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    try { if (collectAll()) continue; }
    finally { if (cancelled()) { cursor.pk = fallback; return cursor; } }
    break;
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    cursor[`sk`] = { ...cursor.sk };
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    cursor.pk = { ...cursor[`pk`] };
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
    cursor[`${key}`] = { ...cursor.sk };
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    try { if (collectAll()) continue; }
    finally {
      try { cursor = null; await saveCheckpoint(); return page; }
      catch { recordFailure(); }
    }
    break;
  }
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    try { if (collectAll()) continue; }
    finally {
      try { await saveCheckpoint(); cursor = null; return page; }
      catch { recordFailure(); }
    }
    break;
  }
  for (let n = 0; n < 3; n++) {
    await pause(10);
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExpressionAttributeValues: { ":pk": { S: "A" } }, ExclusiveStartKey: cursor, Limit: 1 }));
    cursor = page.LastEvaluatedKey;
    try { if (collectAll()) continue; }
    finally {
      try { await saveCheckpoint(); n = 0; return page; }
      catch { recordFailure(); }
    }
  }
}
