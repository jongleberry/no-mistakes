import * as db from "@example/db";
import { beginTransaction, cursorRows, note, onCommit, query, strip, withSavepoint } from "@example/db";
import { archiveItem, lockItem } from "../lib/items";
import { lockOutside } from "../lib/replaced";

export async function plain(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, options);
}

export async function spreadFirst(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, { ...options, notify: false });
}

export async function spreadLast(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await archiveItem(id, { notify: false, ...options });
}

export async function spreadDefaults(id: string, notify: boolean) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const defaults = { notify: false };
  await archiveItem(id, { ...options, ...defaults });
  await archiveItem(id, { ...options, ...(notify ? { notify } : {}) });
  await archiveItem(id, { ...options, ...(notify && { notify }) });
}

export async function spreadVariable(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const quiet = { ...options, notify: false };
  await archiveItem(id, quiet);
}

// `lockItem` gets another executor, so its lock is not taken in `tx`.
export async function replaced(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const replacement = { query: other };
  await lockItem(id, { ...options, query: other });
  await lockItem(id, { ...options, ...replacement });
}

export async function replacedInHelper(id: string) {
  await using tx = await beginTransaction();
  await lockOutside(id, { query: tx });
}

export async function replacedInCopy(id: string, { other }: { other: any }) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const copy = { ...options, query: other };
  await lockItem(id, copy);
}

// Reading `last`, or handing it over after the spread, changes nothing before it.
export async function replacedThenUsed(id: string, other: any) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  const last: any = { query: other, notify: false };
  if (last.notify) return;
  await lockItem(id, { ...options, ...last });
  strip(last);
}

export async function replacedByExecutor(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await lockItem(id, { ...options, query });
  await lockItem(id, { ...options, query: null });
}

export async function executor(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await query("SELECT id FROM items WHERE id = $1", [id], { ...options, notify: false });
}

// The library runs its own SQL on a copy it receives.
export async function givenToLibrary(id: string) {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  const next = { ...settings, notify: false };
  await note(id, next);
}

async function joinWithoutLock(id: string, query: any) {
  const settings = { query };
  const next = { ...settings, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1", [id]);
  });
}

// `query: null` leaves nothing of the transaction to join.
async function lockApart(id: string, query: any) {
  const settings = { query };
  const next = { ...settings, query: null };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

async function lockApartAtTheCall(id: string, query: any) {
  const settings = { query };
  await beginTransaction({ ...settings, query: null }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function helpersWithoutLock(id: string) {
  await using tx = await beginTransaction();
  await joinWithoutLock(id, tx);
  await lockApart(id, tx);
  await lockApartAtTheCall(id, tx);
}

export async function joinedWithoutLock(id: string) {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  await beginTransaction({ query: tx }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1", [id]);
    await archiveItem(id, { query: inner });
  });
  await beginTransaction({ ...settings }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1", [id]);
  });
  await cursorRows("SELECT id FROM items", { ...settings });
}

// Registers work for later. The callback runs no SQL and gets no transaction.
export async function registersCallback(id: string) {
  await using tx = await beginTransaction();
  onCommit({ query: tx }, () => note(id));
}

// Nothing after `query` can replace the transaction with an unread executor.
async function passRest(id: string, { query, ...rest }: any) {
  await archiveItem(id, { query, ...rest });
}

export async function namedThenKnown(id: string, notify: boolean) {
  await using tx = await beginTransaction();
  const defaults = { notify: false };
  await archiveItem(id, { query: tx, ...defaults });
  await archiveItem(id, { query: tx, ...(notify ? { notify } : {}) });
  await archiveItem(id, { query: tx, ...(notify ? { notify } : undefined) });
  await archiveItem(id, { query: tx, ...(notify ? { notify } : null) });
  await archiveItem(id, { query: tx, ...(notify && { notify }) });
  await archiveItem(id, { query: tx, ...undefined });
  await archiveItem(id, { query: tx, ...null });
  await passRest(id, { query: tx });
  await notifyInHelper(id, tx, notify);
}

async function notifyInHelper(id: string, query: any, notify: boolean) {
  await archiveItem(id, { query, ...(notify ? { notify } : undefined) });
}

export async function namedThenReplaced(id: string) {
  await using tx = await beginTransaction();
  await lockItem(id, { query: tx, ...{ query: null } });
}

export async function savepointsWithoutLock(id: string) {
  await using tx = await beginTransaction();
  await withSavepoint(tx, async (inner: any) => inner("SELECT id FROM items"));
  await withSavepoint({ query: tx }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1", [id]);
  });
  await db.withSavepoint(tx, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1", [id]);
  });
}

// The callback gets rows, not the transaction.
export async function readsRows() {
  await using tx = await beginTransaction();
  await note(tx, (row: any) => row.id);
  await note({ query: tx }, (row: any) => row.id);
}
