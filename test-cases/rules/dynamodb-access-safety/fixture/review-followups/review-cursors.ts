import { DynamoDBClient, QueryCommand } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
const primary = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" });
const fallback = new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :fallback" });

export async function readsFallbackItems() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return page.Items;
}

export async function forwardsFallbackResponse() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return page;
}

export async function readsBeforeDeleting(strip) {
  const page = await client.send(primary);
  if (strip && page.LastEvaluatedKey) delete page.LastEvaluatedKey;
  return page;
}

export async function canDeleteBeforeReading(strip) {
  const page = await client.send(primary);
  if (strip || page.LastEvaluatedKey) delete page.LastEvaluatedKey;
  return page;
}

export async function forwardsSelectedCursor() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function forwardsDifferentCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  return { items: page.Items, next: original.LastEvaluatedKey };
}

export async function forwardsClearedCursor() {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function conditionallyCopiesWithoutCursor(omitCursor) {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  omitCursor && (page = { ...page, LastEvaluatedKey: undefined });
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function conditionallyPairsOldCursor(refresh) {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  const saved = page;
  if (refresh) {
    page = await client.send(primary);
  }
  return { items: page.Items, next: saved.LastEvaluatedKey };
}

export async function onlyClearsFallbackCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  if (page !== original) delete page.LastEvaluatedKey;
  return { items: original.Items, next: original.LastEvaluatedKey };
}

export async function canClearOriginalCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return { items: original.Items, next: original.LastEvaluatedKey };
}

export async function discardsPageBeforeReturning(discard) {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  if (discard) {
    delete page.LastEvaluatedKey;
    return null;
  }
  return { items: page.Items, next: page.LastEvaluatedKey };
}

export async function returnsRefreshedPageSeparately(refresh) {
  let page = await client.send(primary);
  !page.Count && (page = await client.send(fallback));
  const saved = page;
  if (refresh) {
    page = await client.send(primary);
    return { items: page.Items, next: page.LastEvaluatedKey };
  }
  return { items: page.Items, next: saved.LastEvaluatedKey };
}

export async function savesCursorBeforeDeleting() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  const next = original.LastEvaluatedKey;
  delete page.LastEvaluatedKey;
  return { items, next };
}

export async function savesOnlyItemsBeforeDeleting() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  delete page.LastEvaluatedKey;
  return { items, next: original.LastEvaluatedKey };
}

export async function forwardsOriginalAfterPossibleDelete() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return original;
}

export async function returnsSavedItemsOnStrippingPath(strip) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function returnsItemsWithoutReadingCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return original.Items;
}

export async function triesCursorBeforeItems() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return { next: original.LastEvaluatedKey, items: original.Items };
}

export async function returnsDirectItemsOnStrippingPath(strip) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items: original.Items };
  }
  return { items: original.Items, next: original.LastEvaluatedKey };
}

export async function capturesResponseBeforeReassignment() {
  let page = await client.send(primary);
  return { items: page.Items, primary: page, fallback: (page = await client.send(fallback)) };
}

export async function mutatesCapturedResponse() {
  const page = await client.send(primary);
  return { items: page.Items, primary: page, removed: delete page.LastEvaluatedKey };
}

export async function spreadsItemsAfterFullResponse() {
  const page = await client.send(primary);
  return { page, ...{ items: page.Items } };
}

export async function spreadOverwritesFullResponse() {
  const page = await client.send(primary);
  return { page, ...{ page: null, items: page.Items } };
}

export async function spreadsMetadataAfterSavedItems(strip) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items, ...{ source: "orders" } };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function methodOverwritesFullResponse() {
  const page = await client.send(primary);
  return { page, ...{ ...{ page() {}, items: page.Items } } };
}

export async function spreadsUnknownMetadataAfterSavedItems(strip, metadata) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items, ...metadata };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function overwritesSavedItemsAfterUnknownSpread(strip, metadata) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items, ...metadata, ...{ items: [] } };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function returnsDefaultedSavedItemsAfterUnknownSpread(strip, metadata) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items, ...metadata, ...{ items: items ?? [] } };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function returnsSelectedSavedItems(strip, keepItems) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items: keepItems ? items : [] };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function usesTruthyItemsWithoutReturningThem(strip) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { items: items && [] };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function skipsUnreachableSavedItems(strip) {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  const items = original.Items;
  if (strip) {
    delete page.LastEvaluatedKey;
    return { conditional: false ? items : [], logical: false && items };
  }
  return { items, next: original.LastEvaluatedKey };
}

export async function spreadsOriginalCursorBeforeReturningItems() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  return { ...original, items: original.Items, selectedCount: page.Items?.length };
}

export async function returnsSameItemsWithoutSpreadingOriginalCursor() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  return { items: original.Items, selectedCount: page.Items?.length };
}

export async function overwritesComputedCursorFromSpread() {
  const page = await client.send(primary);
  return { ...{ next: page["LastEvaluatedKey"] }, items: page.Items, next: undefined };
}

export async function keepsComputedCursorFromSpread() {
  const page = await client.send(primary);
  return { ...{ next: page["LastEvaluatedKey"] }, items: page.Items };
}

export async function capturesComputedCursorBeforeDeletion() {
  const page = await client.send(primary);
  return { next: page["LastEvaluatedKey"], items: page.Items, removed: delete page.LastEvaluatedKey };
}

export async function readsComputedCursorAfterPossibleDeletion() {
  const original = await client.send(primary);
  let page = original;
  !page.Count && (page = await client.send(fallback));
  delete page.LastEvaluatedKey;
  return { items: original.Items, next: original["LastEvaluatedKey"] };
}

export async function keepsPriorExitLossDespiteLaterComputedCursor(early) {
  const page = await client.send(primary);
  if (early) {
    delete page.LastEvaluatedKey;
    return page.Items;
  }
  return { items: page.Items, next: page["LastEvaluatedKey"] };
}

export async function dropsCursorOnEarlyItemsOnlyExit(early) {
  const page = await client.send(primary);
  if (early) return page.Items;
  return { next: page["LastEvaluatedKey"], items: page.Items, removed: delete page.LastEvaluatedKey };
}

export async function returnsPageWithItemsFromSameResponse() {
  const page = await client.send(primary);
  return { page, items: page.Items };
}

export async function returnsOnlyOneItemByContract(early) {
  const page = await client.send(
    new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", Limit: 1 }),
  );
  if (early) return page.Items;
  return { next: page["LastEvaluatedKey"], items: page.Items, removed: delete page.LastEvaluatedKey };
}

export async function onlyReturnsItemsWhenComputedCursorIsAbsent() {
  const page = await client.send(primary);
  if (!page["LastEvaluatedKey"]) return page.Items;
  return page;
}

export async function checksComputedCursorWithinComposedGuard(force) {
  const page = await client.send(primary);
  if (!page["LastEvaluatedKey"] && force) return page.Items;
  return page;
}

export async function returnsItemsWithoutInspectingDynamicProperty(key) {
  const page = await client.send(primary);
  if (!page[key]) return page.Items;
  return page;
}

export async function maySkipComputedCursorInspection(force) {
  const page = await client.send(primary);
  if (force || !page["LastEvaluatedKey"]) return page.Items;
  return page;
}

export async function mayReturnItemsAfterCheckingCursor(force) {
  const page = await client.send(primary);
  if (!page["LastEvaluatedKey"] || force) return page.Items;
  return page;
}

export async function returnsItemsOnlyWhenCursorIsPresent() {
  const page = await client.send(primary);
  if (page["LastEvaluatedKey"]) return page.Items;
  return page;
}

export async function joinsCursorSavedOrAbsent() {
  const page = await client.send(primary);
  let next;
  if (page["LastEvaluatedKey"]) next = page.LastEvaluatedKey;
  return { items: page.Items, next };
}

export async function cursorSavingBranchCanBeSkipped(saveCursor) {
  const page = await client.send(primary);
  let next;
  if (page["LastEvaluatedKey"] && saveCursor) next = page.LastEvaluatedKey;
  return { items: page.Items, next };
}

export async function checksCountAfterProvingCursorAbsent() {
  const page = await client.send(primary);
  if (!page["LastEvaluatedKey"] && page.Count > 0) return page.Items;
  return page;
}

export async function callsEffectAfterProvingCursorAbsent(makeCursor) {
  const page = await client.send(primary);
  if (!page["LastEvaluatedKey"] && makeCursor(page)) return page.Items;
  return page;
}
