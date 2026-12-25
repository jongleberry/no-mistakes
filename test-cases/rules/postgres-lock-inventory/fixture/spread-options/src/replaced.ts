// A `query:` after the spread that can be the same transaction: each call
// lists the lock of its helper.
import { beginTransaction, query, wrap } from "@example/db";
import {
  lockCallback,
  lockCallbackSettings,
  lockJoined,
  lockJoinedQuery,
  lockMerged,
  lockReassigned,
  lockResolved,
  lockResolvedInline,
  lockSame,
  lockSetLater,
  lockWith,
} from "../lib/replaced";

export async function resolved(id: string) {
  await using tx = await beginTransaction();
  await lockResolved(id, { query: tx });
}

export async function resolvedInline(id: string) {
  await using tx = await beginTransaction();
  await lockResolvedInline(id, { query: tx });
}

export async function joined(id: string) {
  await using tx = await beginTransaction();
  await lockJoined(id, { query: tx });
}

export async function joinedQuery(id: string) {
  await using tx = await beginTransaction();
  await lockJoinedQuery(id, { query: tx });
}

export async function callback(id: string) {
  await using tx = await beginTransaction();
  await lockCallback(id, { query: tx });
}

export async function callbackSettings(id: string) {
  await using tx = await beginTransaction();
  await lockCallbackSettings(id, { query: tx });
}

export async function same(id: string) {
  await using tx = await beginTransaction();
  await lockSame(id, { query: tx });
}

export async function reassigned(id: string) {
  await using tx = await beginTransaction();
  await lockReassigned(id, { query: tx }, query);
}

export async function setLater(id: string) {
  await using tx = await beginTransaction();
  await lockSetLater(id, { query: tx });
}

export async function merged(id: string) {
  await using tx = await beginTransaction();
  await lockMerged(id, { query: tx });
}

export async function savepointArgument(id: string) {
  await using tx = await beginTransaction();
  const inner = await tx.savepoint();
  await lockWith(id, { query: tx }, inner);
}

export async function wrappedArgument(id: string) {
  await using tx = await beginTransaction();
  await lockWith(id, { query: tx }, wrap(tx));
}

// `other` is another executor here, but the helper alone cannot show it.
export async function otherArgument(id: string, other: any) {
  await using tx = await beginTransaction();
  await lockWith(id, { query: tx }, other);
}

export async function anotherTransaction(id: string) {
  await using tx = await beginTransaction();
  await using second = await beginTransaction();
  const first = { query: tx };
  const last = { query: second };
  await lockItemOnce(id, first, last);
}

async function lockItemOnce(id: string, first: any, last: any) {
  await lockWith(id, first, last.query);
}
