// The object that replaces `query` is changed after its declaration, so it may
// hold the transaction opened here: each function keeps a gap.
import { beginTransaction, merge, strip, wrap } from "@example/db";
import { lockItem } from "../lib/items";

export async function assigned(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last: any = { query: null };
  last.query = inner;
  await lockItem(id, { ...options, ...last });
}

export async function assignedInBranch(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last: any = { query: null, notify: false };
  if (id) last.query = inner;
  await lockItem(id, { ...options, ...last });
}

export async function assignedWhenUnset(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last: any = { query: undefined };
  last.query ??= inner;
  await lockItem(id, { ...options, ...last });
}

export async function assignedByKey(id: string, key: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last: any = { query: null };
  last[key] = inner;
  await lockItem(id, { ...options, ...last });
}

export async function assignedInPattern(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last = { query: null };
  [(last as any).query] = await tx.savepoints();
  await lockItem(id, { ...options, ...last });
}

export async function objectAssign(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last: any = { query: null };
  Object.assign(last, { query: inner });
  await lockItem(id, { ...options, ...last });
}

export async function objectAssignUnread(id: string, extra: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last: any = { query: undefined };
  Object.assign(last, extra);
  await lockItem(id, { ...options, ...last });
}

// Without a `query` of its own, `last` leaves the one of `options`.
export async function deleted(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last: any = { query: other };
  delete last.query;
  await lockItem(id, { ...options, ...last });
}

export async function givenToCall(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last: any = { query: other };
  strip(last);
  await lockItem(id, { ...options, ...last });
}

export async function givenWithSource(id: string, other: any, extra: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last: any = { query: other };
  merge(last, extra);
  await lockItem(id, { ...options, ...last });
}

export async function givenByName(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last: any = { query: null };
  const same = last;
  same.query = inner;
  await lockItem(id, { ...options, ...last });
}

// The second pass spreads what the first one gave away.
export async function givenInLoop(ids: string[], other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last: any = { query: other };
  for (const id of ids) {
    await lockItem(id, { ...options, ...last });
    strip(last);
  }
}

export async function ownMethod(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last: any = { query: other };
  last.reset();
  await lockItem(id, { ...options, ...last });
}

export async function copyAssigned(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const copy: any = { ...options, query: null };
  copy.query = inner;
  await lockItem(id, copy);
}

export async function copyOfChanged(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last: any = { query: null };
  last.query = inner;
  const copy = { ...options, ...last };
  await lockItem(id, copy);
}

// `last` held another transaction, and may hold `tx` when it is spread.
export async function changedFromAnother(id: string) {
  await using tx = await beginTransaction();
  await using second = await beginTransaction();
  const options = { query: tx };
  const last = { query: second };
  last.query = wrap(id);
  await lockItem(id, { ...options, ...last });
}

export async function changedFromAnotherInCopy(id: string) {
  await using tx = await beginTransaction();
  await using second = await beginTransaction();
  const options = { query: tx };
  const last = { query: second };
  last.query = wrap(id);
  const copy = { ...options, ...last };
  await lockItem(id, copy);
}
