// The same calls as in `library-gaps.ts`, with an object that has no spread. Each
// lists its lock.
import { beginTransaction, cursorRows } from "@example/db";

export async function readsPlain() {
  await using tx = await beginTransaction();
  const next = { query: tx, notify: false };
  await cursorRows("SELECT id FROM items FOR UPDATE", next);
}

export async function joinsPlain(id: string) {
  await using tx = await beginTransaction();
  const next = { query: tx, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}
