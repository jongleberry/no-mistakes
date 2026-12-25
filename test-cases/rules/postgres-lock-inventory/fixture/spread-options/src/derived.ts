// A `query:` after the spread that may come from the transaction opened here:
// each function keeps a gap.
import { beginTransaction, wrap } from "@example/db";
import { lockItem } from "../lib/items";
import { lockNestedWith } from "../lib/replaced";

export async function savepoint(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  await lockItem(id, { ...options, query: inner });
}

export async function wrapped(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, { ...options, query: wrap(tx) });
}

export async function spreadDerived(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const last = { query: inner };
  await lockItem(id, { ...options, ...last });
}

export async function copyDerived(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const inner = await tx.savepoint();
  const copy = { ...options, query: inner, client: tx };
  await lockItem(id, copy);
}

export async function method(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, { ...options, query: (sql: string) => wrap(tx, sql) });
}

export async function shorthandMethod(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, {
    ...options,
    query(sql: string) {
      return wrap(tx, sql);
    },
  });
}

export async function savepointCallback(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await tx.savepoint(async (inner: any) => {
    await lockItem(id, { ...options, query: inner });
  });
}

// `tx` may join the transaction in `outer`.
export async function joinsParameter(id: string, outer: any) {
  await using tx = await beginTransaction(outer);
  const options = { query: tx };
  await lockItem(id, { ...options, query: outer });
}

export async function joinsAlias(id: string, base: any) {
  const settings = { query: base };
  await using tx = await beginTransaction(settings);
  const options = { query: tx };
  await lockItem(id, { ...options, query: base });
}

export async function joinsInCallback(id: string, parent: any) {
  await beginTransaction(parent, { retries: 2 }, async (tx: any) => {
    const options = { query: tx };
    await lockItem(id, { ...options, query: parent });
  });
}

export async function assignedParameter(id: string, run: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  run = await tx.savepoint();
  await lockItem(id, { ...options, query: run });
}

export async function redeclaredParameter(id: string, later: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  if (id) {
    var later = await tx.savepoint();
  }
  await lockItem(id, { ...options, query: later });
}

export async function nested(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockNestedWith(id, { queryOptions: options }, other);
}

export async function loopValue(id: string, each: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  for (each of [await tx.savepoint()]) {
    await lockItem(id, { ...options, query: each });
  }
}

export async function loopKey(id: string, name: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  for (name in await tx.savepoint()) {
    await lockItem(id, { ...options, query: name });
  }
}

export async function loopPattern(id: string, part: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  for ({ part } of [{ part: await tx.savepoint() }]) {
    await lockItem(id, { ...options, query: part });
  }
}

export async function loopRedeclared(id: string, kept: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  for (var kept of [await tx.savepoint()]) {
    await tx("SELECT 1");
  }
  await lockItem(id, { ...options, query: kept });
}
