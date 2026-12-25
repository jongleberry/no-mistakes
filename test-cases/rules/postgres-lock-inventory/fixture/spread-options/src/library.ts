// A copy of an options object given to the library, in a helper: each function
// that calls one lists its lock.
import { beginTransaction, cursorRows } from "@example/db";

async function joinCopy(id: string, query: any) {
  const settings = { query };
  const next = { ...settings, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

async function joinSpread(id: string, query: any) {
  const settings = { query };
  await beginTransaction({ ...settings, notify: false }, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

async function joinCopyOfCopy(id: string, query: any) {
  const settings = { query, label: "items" };
  const quiet = { ...settings };
  const next = { ...quiet, retries: 2 };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

async function joinParameterCopy(id: string, options: any) {
  const next = { ...options, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

async function readCopy(query: any) {
  const settings = { query, label: "items" };
  const next = { ...settings, notify: false };
  await cursorRows("SELECT id FROM items FOR UPDATE", next);
}

async function readSpread(query: any) {
  const settings = { query };
  await cursorRows("SELECT id FROM items FOR UPDATE", { ...settings, notify: false });
}

export async function joinsCopy(id: string) {
  await using tx = await beginTransaction();
  await joinCopy(id, tx);
}

export async function joinsSpread(id: string) {
  await using tx = await beginTransaction();
  await joinSpread(id, tx);
}

export async function joinsCopyOfCopy(id: string) {
  await using tx = await beginTransaction();
  await joinCopyOfCopy(id, tx);
}

export async function joinsParameterCopy(id: string) {
  await using tx = await beginTransaction();
  await joinParameterCopy(id, { query: tx });
}

export async function readsCopy() {
  await using tx = await beginTransaction();
  await readCopy(tx);
}

export async function readsSpread() {
  await using tx = await beginTransaction();
  await readSpread(tx);
}

// Built once with a value that is read from another object, and without a spread.
async function joinBesideMember(query: any, input: any) {
  const next = { query, actorId: input.actorId };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [input.id]);
  });
}

async function joinOptionMember(options: any, id: string) {
  const next = { query: options.query, id };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function joinsBesideMember(input: any) {
  await using tx = await beginTransaction();
  await joinBesideMember(tx, input);
}

export async function joinsOptionMember(id: string) {
  await using tx = await beginTransaction();
  await joinOptionMember({ query: tx }, id);
}
