// A callback that joins the transaction opened around it, and declared SQL beside a
// spread. Each function lists one lock; `readsText` keeps a gap.
import * as db from "@example/db";
import { beginTransaction, cursorRows, getQuery, withSavepoint } from "@example/db";
import { lockItem } from "../lib/items";

export async function joinsAtTheCall(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function joinsMember(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async (inner: any) => {
    await inner.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function joinsItself(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction(tx, function (inner: any) {
    return inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function joinsSpreadAtTheCall(id: string) {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  await beginTransaction({ ...settings }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function joinsTwice(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async (outer: any) => {
    await beginTransaction({ query: outer }, async (inner: any) => {
      await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
    });
  });
}

export async function readsSpreadAtTheCall() {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  await cursorRows("SELECT id FROM items FOR UPDATE", { ...settings });
}

async function lockOn(id: string, run: any) {
  await run("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
}

export async function passesInner(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async (inner: any) => {
    await lockOn(id, inner);
  });
}

export async function passesInnerOptions(id: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async (inner: any) => {
    await lockItem(id, { query: inner });
  });
}

export async function readsText(id: string, sql: string) {
  await using tx = await beginTransaction();
  await beginTransaction({ query: tx }, async (inner: any) => {
    await inner(sql, [id]);
  });
}

// The value after the spread may be the caller's transaction.
async function joinUnread(id: string, query: any) {
  const settings = { query };
  await beginTransaction({ ...settings, query: getQuery() }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

async function joinUnreadOptions(id: string, options: any) {
  const other = getQuery();
  await beginTransaction({ ...options, query: other }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function joinsUnread(id: string) {
  await using tx = await beginTransaction();
  await joinUnread(id, tx);
}

export async function joinsUnreadOptions(id: string) {
  await using tx = await beginTransaction();
  await joinUnreadOptions(id, { query: tx });
}

// A function of the library that is not a configured factory.
export async function savepointItself(id: string) {
  await using tx = await beginTransaction();
  await withSavepoint(tx, async (inner: any) =>
    inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]),
  );
}

export async function savepointAtTheCall(id: string) {
  await using tx = await beginTransaction();
  await withSavepoint({ query: tx }, async (inner: any) => {
    await inner.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function savepointOfNamespace(id: string) {
  await using tx = await beginTransaction();
  await db.withSavepoint({ query: tx }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}
