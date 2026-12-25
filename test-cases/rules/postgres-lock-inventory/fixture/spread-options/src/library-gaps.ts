// A copy of an options object given to the library where its SQL is not read: in
// the function that opens the transaction, and in a helper whose copy holds no
// `query` or passes SQL to a function that is not declared. Each keeps a gap.
import { beginTransaction, cursorRows, note } from "@example/db";

export async function joins(id: string) {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  const next = { ...settings, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function reads() {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  const next = { ...settings, notify: false };
  await cursorRows("SELECT id FROM items FOR UPDATE", next);
}

export async function passesSql() {
  await using tx = await beginTransaction();
  const settings = { query: tx };
  const next = { ...settings, notify: false };
  await note("SELECT id FROM items FOR UPDATE", next);
}

export async function joinsClient(id: string, client: any) {
  const settings = { client };
  const next = { ...settings, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function joinsNested(id: string, query: any) {
  const settings = { query };
  const next = { query: settings };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}

export async function passesSqlOn(query: any) {
  const settings = { query };
  const next = { ...settings, notify: false };
  await note("SELECT id FROM items FOR UPDATE", next);
}

export async function calls(id: string) {
  await using tx = await beginTransaction();
  await joinsClient(id, tx);
  await joinsNested(id, tx);
  await passesSqlOn(tx);
}
