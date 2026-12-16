import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });

export async function conditionallyRedeclaresPage(refresh) {
  var page = await client.send(query);
  if (refresh) {
    var page = await client.send(query);
  }
  return page.Items;
}

export async function forwardsEitherPage(refresh) {
  var page = await client.send(query);
  if (refresh) {
    var page = await client.send(query);
  }
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function savesItemsAndCursor() {
  const page = await client.send(query);
  const items = page.Items;
  const next = page.LastEvaluatedKey;
  delete page.LastEvaluatedKey;
  return { items, next };
}

export async function dropsCursorOnAnotherPath(drop) {
  const page = await client.send(query);
  const items = page.Items;
  const next = page.LastEvaluatedKey;
  if (drop) {
    delete page.LastEvaluatedKey;
    return { items };
  }
  delete page.LastEvaluatedKey;
  return { items, next };
}

export async function forwardsWithNullDefault() {
  const page = await client.send(query);
  return { items: page.Items, next: page.LastEvaluatedKey ?? null };
}

export async function mayReplacePresentCursor(keep) {
  const page = await client.send(query);
  return { items: page.Items, next: (keep ? page.LastEvaluatedKey : undefined) ?? null };
}

export async function overwritesDefaultedCursor() {
  const page = await client.send(query);
  return { items: page.Items, next: page.LastEvaluatedKey ?? null, ...{ next: null } };
}

export async function switchCanDropSavedCursor(mode) {
  const page = await client.send(query);
  const items = page.Items;
  const next = page.LastEvaluatedKey;
  switch (mode) {
    case "drop":
      delete page.LastEvaluatedKey;
      break;
    default:
      return { items, next };
  }
  return { items };
}

export async function switchAlwaysForwardsSavedCursor(mode) {
  const page = await client.send(query);
  const items = page.Items;
  const next = page.LastEvaluatedKey;
  switch (mode) {
    case "remove":
      delete page.LastEvaluatedKey;
      break;
    default:
      return { items, next };
  }
  return { items, next };
}

export async function initializesInStandaloneBlock() {
  {
    var page = await client.send(query);
  }
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function forwardsEitherPageWithNullDefault(refresh) {
  var page = await client.send(query);
  if (refresh) {
    var page = await client.send(query);
  }
  return { items: page.Items, next: page.LastEvaluatedKey ?? null };
}

export async function switchCanFallThroughWithoutCursor(mode) {
  const page = await client.send(query);
  const items = page.Items;
  const next = page.LastEvaluatedKey;
  switch (mode) {
    case "forward":
      return { items, next };
    case "remove":
      delete page.LastEvaluatedKey;
      consume(items);
  }
  return { items };
}

export async function losesCursorAfterSwitchAssignment(mode) {
  let page;
  switch (mode) {
    case "list":
      page = await client.send(query);
      break;
    default:
      return null;
  }
  return page.Items;
}

export async function forwardsCursorAfterSwitchAssignment(mode) {
  let page;
  switch (mode) {
    case "list":
      page = await client.send(query);
      break;
    default:
      return null;
  }
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function conditionalSwitchAssignment(mode, replace) {
  let page = await client.send(query);
  switch (mode) {
    case "list":
      if (replace) page = await client.send(query);
      break;
    default:
      return page;
  }
  return page.Items;
}

export async function conditionalBreakKeepsCursorOnContinuingArm(mode, skip) {
  let page = await client.send(query);
  switch (mode) {
    case "list":
      if (skip) {
        page = undefined;
        break;
      }
      return { items: page.Items, next: page.LastEvaluatedKey };
    default:
      return null;
  }
  return null;
}

export async function catchFallbackCanDropOriginalCursor(mode) {
  const singlePageQuery = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :pk",
    Limit: 1,
  });
  let page = await client.send(query);
  switch (mode) {
    case "list":
      try {
        validate();
      } catch {
        page = await client.send(singlePageQuery);
      }
      return page.Items;
    default:
      return null;
  }
}
