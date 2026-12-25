import { beginTransaction, query } from "@example/db";

// The conditional write makes the lock redundant.
export async function redundant(id: number) {
  await using tx = await beginTransaction();
  await tx.query("SELECT 1 FROM ONLY items WHERE id = $1 FOR UPDATE", [id]);
  await tx.query("UPDATE items SET state = 'done' WHERE id = $1 AND state = 'open'", [id]);
}

// The read through the spread is in the same transaction, so the lock is of use.
export async function readThroughSpread(id: number) {
  await using tx = await beginTransaction();
  await tx.query("SELECT 1 FROM ONLY items WHERE id = $1 FOR UPDATE", [id]);
  await tx.query("UPDATE items SET state = 'done' WHERE id = $1 AND state = 'open'", [id]);
  const options = { query: tx };
  await query("SELECT state FROM items WHERE id = $1", [id], { ...options, notify: false });
}

// A write with options is not compared with the lock before it.
export async function writtenThroughSpread(id: number) {
  await using tx = await beginTransaction();
  await tx.query("SELECT 1 FROM ONLY items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  await query("UPDATE items SET state = 'done' WHERE id = $1 AND state = 'open'", [id], {
    ...options,
    notify: false,
  });
}
