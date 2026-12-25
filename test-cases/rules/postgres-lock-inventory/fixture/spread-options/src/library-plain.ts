// The same calls as in `library-gaps.ts`, with an object that has no spread.
import { beginTransaction, cursorRows } from "@example/db";

// Lists its lock.
export async function readsPlain() {
  await using tx = await beginTransaction();
  const next = { query: tx, notify: false };
  await cursorRows("SELECT id FROM items FOR UPDATE", next);
}

// Not read, and without a gap: https://github.com/jongleberry/no-mistakes/issues/9261
export async function joinsPlain(id: string) {
  await using tx = await beginTransaction();
  const next = { query: tx, notify: false };
  await beginTransaction(next, async (inner: any) => {
    await inner("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  });
}
