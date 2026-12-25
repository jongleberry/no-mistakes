import { beginTransaction, getQuery, query, type QueryOptions } from "@example/db";
import { lockItem } from "./items";

function getExecutor(options: QueryOptions) {
  return options.query ?? query;
}

export async function lockResolved(id: string, options: QueryOptions) {
  const run = getExecutor(options);
  await lockItem(id, { ...options, query: run });
}

export async function lockResolvedInline(id: string, options: QueryOptions) {
  await lockItem(id, { ...options, query: getQuery(options) });
}

export async function lockJoined(id: string, options: QueryOptions) {
  await using tx = await beginTransaction(options);
  await lockItem(id, { ...options, query: tx });
}

export async function lockJoinedQuery(id: string, options: QueryOptions) {
  await using tx = await beginTransaction(options.query);
  await lockItem(id, { ...options, query: tx });
}

export async function lockCallback(id: string, options: QueryOptions) {
  await beginTransaction(options, async (tx: any) => {
    await lockItem(id, { ...options, query: tx });
  });
}

export async function lockCallbackSettings(id: string, options: QueryOptions) {
  await beginTransaction(options, { retries: 2 }, async (tx: any) => {
    await lockItem(id, { ...options, query: tx });
  });
}

export async function lockSame(id: string, options: QueryOptions) {
  await lockItem(id, { ...options, query: options.query });
}

export async function lockReassigned(id: string, options: QueryOptions, other: any) {
  other = options.query;
  await lockItem(id, { ...options, query: other });
}

// The copy gets the caller's executor back after its declaration.
export async function lockSetLater(id: string, options: any) {
  const next: any = { ...options, query: undefined };
  next.query = getExecutor(options);
  await lockItem(id, next);
}

export async function lockMerged(id: string, options: any) {
  const next: any = { ...options, query: undefined };
  Object.assign(next, options);
  await lockItem(id, next);
}

// The caller decides whether `other` is another executor.
export async function lockWith(id: string, options: QueryOptions, other: any) {
  await lockItem(id, { ...options, query: other });
}

export async function lockNestedWith(id: string, input: { queryOptions: any }, other: any) {
  await lockItem(id, { ...input.queryOptions, query: other });
}

export async function lockOutside(id: string, options: QueryOptions) {
  await lockItem(id, { ...options, query });
  await lockItem(id, { ...options, query: undefined });
  await lockItem(id, { ...options, query: null });
}
