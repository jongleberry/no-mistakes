import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});
const query = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });

export async function catchFallbackCanDropOriginalCursorAfterBreak(mode) {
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
      break;
    default:
      return null;
  }
  return page.Items;
}

export async function caughtThrowCanDropTheReplacementCursor(mode, refresh) {
  const singlePageQuery = new QueryCommand({
    TableName: "orders",
    KeyConditionExpression: "pk = :pk",
    Limit: 1,
  });
  let page = await client.send(singlePageQuery);
  switch (mode) {
    case "list":
      try {
        if (refresh) {
          page = await client.send(query);
          throw new Error("fallback");
        }
      } catch {
        return page.Items;
      }
      break;
    default:
      return null;
  }
  return null;
}

export async function forwardsCursorAfterFinally(mode) {
  let page;
  switch (mode) {
    case "list":
      try {
        audit();
      } finally {
        page = await client.send(query);
      }
      break;
    default:
      return null;
  }
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function conditionalFinallyCanSkipReplacement(mode, refresh) {
  let page = await client.send(query);
  switch (mode) {
    case "list":
      try {
        audit();
      } finally {
        if (refresh) page = await client.send(query);
      }
      break;
    default:
      return null;
  }
  return page.Items;
}

export async function uncaughtCancellationDoesNotReturnItems(mode, cancel) {
  const page = await client.send(query);
  switch (mode) {
    case "list":
      if (cancel) {
        delete page.LastEvaluatedKey;
        throw new Error("canceled");
      }
      return { items: page.Items, next: page.LastEvaluatedKey };
    default:
      return null;
  }
}

export async function catchOutsideSwitchDoesNotContaminateOtherCases(mode) {
  const page = await client.send(query);
  try {
    switch (mode) {
      case "cancel":
        delete page.LastEvaluatedKey;
        throw new Error("canceled");
      default:
        return { items: page.Items, next: page.LastEvaluatedKey };
    }
  } catch {
    return null;
  }
}

export async function catchOutsideSwitchCanReturnItemsWithoutCursor(mode) {
  const page = await client.send(query);
  try {
    switch (mode) {
      case "cancel":
        delete page.LastEvaluatedKey;
        throw new Error("canceled");
      default:
        return { items: page.Items, next: page.LastEvaluatedKey };
    }
  } catch {
    return page.Items;
  }
}

export async function finalizerCanReturnItemsAfterRethrow(mode, cancel) {
  const page = await client.send(query);
  switch (mode) {
    case "list":
      try {
        if (cancel) throw new Error("canceled");
      } catch (error) {
        delete page.LastEvaluatedKey;
        throw error;
      } finally {
        return { items: page.Items, next: page.LastEvaluatedKey };
      }
    default:
      return null;
  }
}

export async function itemsAfterCatchHaveNoCursor(mode) {
  const page = await client.send(query);
  try {
    switch (mode) {
      case "fallback":
        throw new Error("fallback");
      default:
        return null;
    }
  } catch {
    if (page.LastEvaluatedKey) return { items: page.Items, next: page.LastEvaluatedKey };
  }
  return page.Items;
}

export async function outerCatchSeesResponseFromInnerFinalizer(mode) {
  let page;
  switch (mode) {
    case "list":
      try {
        try {
          throw new Error("load");
        } finally {
          page = await client.send(query);
        }
      } catch {
        return page.Items;
      }
      break;
    default:
      return null;
  }
  return null;
}

export async function conditionalBreakCanSkipCursorCheck(mode, useCachedPage) {
  const page = await client.send(query);
  try {
    switch (mode) {
      case "fallback":
        if (useCachedPage) break;
        throw new Error("fallback");
      default:
        return null;
    }
  } catch {
    if (page.LastEvaluatedKey) return { items: page.Items, next: page.LastEvaluatedKey };
  }
  return page.Items;
}

export async function cleanupAfterRethrowDoesNotAffectSuccessfulReturn(mode, cancel) {
  const page = await client.send(query);
  switch (mode) {
    case "list":
      try {
        if (cancel) throw new Error("canceled");
      } catch (error) {
        delete page.LastEvaluatedKey;
        throw error;
      } finally {
        audit();
      }
      return { items: page.Items, next: page.LastEvaluatedKey };
    default:
      return null;
  }
}

export async function finalizerBreakCanReturnPageFromRethrow(mode, cancel, allowPartial) {
  const page = await client.send(query);
  switch (mode) {
    default:
      try {
        if (cancel) throw new Error("cancel");
      } catch (error) {
        delete page.LastEvaluatedKey;
        throw error;
      } finally {
        if (allowPartial) break;
      }
  }
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function nestedSwitchExitsBeforeCatchGuard(mode, inner) {
  const page = await client.send(query);
  try {
    switch (mode) {
      case "fallback":
        throw new Error("fallback");
      default:
        switch (inner) {
          case "first":
            return { items: page.Items, next: page.LastEvaluatedKey };
          default:
            return { items: page.Items, next: page.LastEvaluatedKey };
        }
    }
  } catch {
    if (page.LastEvaluatedKey) {
      return { items: page.Items, next: page.LastEvaluatedKey };
    }
  }
  return page.Items;
}

export async function finalizerBreakTargetsItsOwnSwitch(mode, cancel) {
  const page = await client.send(query);
  switch (mode) {
    default:
      try {
        if (cancel) throw new Error("cancel");
      } catch (error) {
        delete page.LastEvaluatedKey;
        throw error;
      } finally {
        switch (mode) {
          default:
            break;
        }
      }
  }
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function callsHoistedHelperBeforeTerminalSwitch(mode, inner) {
  switch (mode) {
    default: {
      const items = await loadItems();
      const page = await loadPage();
      switch (inner) {
        case "skip":
          return null;
        default:
          return { items, page };
      }

      async function loadItems() {
        const page = await client.send(query);
        return page.Items;
      }

      async function loadPage() {
        const page = await client.send(query);
        return { items: page.Items, next: page.LastEvaluatedKey };
      }
    }
  }
}
