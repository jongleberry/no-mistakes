import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});

export async function counted(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    pagesRead += 1;
  } while (cursor && pagesRead < 5);
  return cursor;
}

export async function stopped(cursor) {
  let requests = 0;
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (++requests >= 5) break;
  }
  return cursor;
}

export async function neverGrows(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
  } while (cursor && pagesRead < 5);
  return cursor;
}

export async function reset(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    pagesRead += 1;
    if (page.Items.length === 0) pagesRead = 0;
  } while (cursor && pagesRead < 5);
  return cursor;
}

export async function noLimit(cursor) {
  let pagesRead = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    pagesRead += 1;
  } while (cursor);
  return pagesRead;
}

export async function limitMoves(cursor) {
  let offset = 0;
  let total = 1;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    offset += 1;
    total = offset + 1;
  } while (cursor && offset < total);
  return cursor;
}

export async function limitMovesInFor(cursor, total) {
  for (let n = 0; n < total; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (cursor) total += 1;
  }
  return cursor;
}

export async function limitMovesBeforeContinue(cursor, total) {
  let n = 0;
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (++n >= total) break;
    if (page.Items.length === 0) {
      total += 1;
      continue;
    }
  }
  return cursor;
}

export async function limitReadFromPage(cursor) {
  let n = 0;
  while (cursor) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    const total = page.Count;
    if (++n >= total) break;
  }
  return cursor;
}

export async function limitFromCaller(cursor, maxPages) {
  let n = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    n += 1;
  } while (cursor && n < maxPages);
  for (let i = 0; i < maxPages; i++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    if (!cursor) break;
  }
  return cursor;
}

export async function limitNameInCallback(cursor, max) {
  let largest = 0;
  for (let n = 0; n < max; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    largest = page.Items.reduce((max, item) => Math.max(max, item.size), largest);
    if (!cursor) break;
  }
  return { cursor, largest };
}

export async function counterNameInCallback(cursor, max) {
  const rows = [];
  for (let n = 0; n < max; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    rows.push(...page.Items.map(function (n) { return n.id; }));
    if (!cursor) break;
  }
  return { cursor, rows };
}

export async function counterResetInCallback(cursor) {
  let n = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    n += 1;
    page.Items.forEach((item) => { if (item.restart) n = 0; });
  } while (cursor && n < 5);
  return cursor;
}

export async function limitRaisedInCallback(cursor, total) {
  for (let n = 0; n < total; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    page.Items.forEach(() => total++);
  }
  return cursor;
}

export async function limitRaisedInCallbackOfInnerLoop(cursor, total) {
  for (let n = 0; n < total; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    for (const item of page.Items) {
      item.tags.forEach(() => { total += 1; });
    }
  }
  return cursor;
}

export async function limitRaisedInLoopOfCallback(cursor, total) {
  for (let n = 0; n < total; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    page.Items.forEach(function (item) {
      for (const tag of item.tags) total += tag.pages;
    });
  }
  return cursor;
}

export async function sameNamesLocalToCallback(cursor, max) {
  const sizes = [];
  for (let n = 0; n < max; n++) {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    page.Items.forEach((item) => {
      let n = 0;
      let max = 0;
      for (const tag of item.tags) {
        n += tag.size;
        item.parts.forEach((part) => { max = Math.max(max, part.size); });
      }
      sizes.push(n, max);
    });
    if (!cursor) break;
  }
  return { cursor, sizes };
}

export async function limitFromArrayPattern(cursor, total) {
  let n = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    n += 1;
    [total] = [n + 2];
  } while (cursor && n < total);
  return cursor;
}

export async function limitFromObjectPattern(cursor, total) {
  let n = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    n += 1;
    ({ counts: { total = 1 } } = page);
  } while (cursor && n < total);
  return cursor;
}

export async function otherNamesFromPattern(cursor, max) {
  let n = 0;
  let last, state = {};
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    n += 1;
    ({ max: last = max, size: state.size } = page);
  } while (cursor && n < max);
  return { cursor, last, state };
}

export async function resetInFinalizerAfterContinue(cursor, names) {
  let n = 0;
  do {
    n++;
    try {
      const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
      cursor = page.LastEvaluatedKey;
      if (cursor) continue;
    } finally {
      names.forEach(() => { n = 0; });
    }
    break;
  } while (cursor && n < 5);
  return cursor;
}

export async function resetInLeavingBlock(cursor, names) {
  let n = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    n++;
    if (cancelled()) {
      names.forEach(() => { n = 0; });
      break;
    }
  } while (cursor && n < 5);
  return cursor;
}

export async function limitMovedInUnbracedReturn(cursor, total, done, run) {
  let pages = 0;
  do {
    const page = await client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ExclusiveStartKey: cursor }));
    cursor = page.LastEvaluatedKey;
    pages += 1;
    if (done) return run(() => { total += 1; });
  } while (cursor && pages < total);
  return cursor;
}
