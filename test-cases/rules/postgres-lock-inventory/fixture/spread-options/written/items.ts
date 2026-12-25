import { beginTransaction, query } from "@example/db";

export async function written(id: string) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  await query("UPDATE items SET archived = true WHERE id = $1", [id], options);
}

export async function writtenThroughSpread(id: string) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  await query("UPDATE items SET archived = true WHERE id = $1", [id], {
    ...options,
    notify: false,
  });
}

export async function unwrittenThroughSpread(id: string) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  await query("UPDATE orders SET archived = true WHERE id = $1", [id], {
    ...options,
    notify: false,
  });
}

export async function lockThroughSpread(id: string) {
  await using tx = await beginTransaction();
  const options = { query: tx };
  await query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id], {
    ...options,
    notify: false,
  });
}

export async function replacedBySpread(id: string, other: any) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  await query("UPDATE items SET archived = true WHERE id = $1", [id], {
    ...options,
    query: other,
  });
}

export async function writtenThroughCopy(id: string) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  const quiet = { ...options, notify: false };
  await query("UPDATE items SET archived = true WHERE id = $1", [id], quiet);
}

export async function unwrittenThroughCopy(id: string) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  const quiet = { ...options, notify: false };
  await query("UPDATE orders SET archived = true WHERE id = $1", [id], quiet);
}

export async function changedCopy(id: string, other: any) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
  const options = { query: tx };
  const quiet = { ...options, notify: false };
  quiet.query = other;
  await query("UPDATE items SET archived = true WHERE id = $1", [id], quiet);
}

export async function sharedThenWritten(id: string) {
  await using tx = await beginTransaction();
  await tx.query("SELECT id FROM items WHERE id = $1 FOR SHARE", [id]);
  const options = { query: tx };
  await query("UPDATE items SET archived = true WHERE id = $1", [id], {
    ...options,
    notify: false,
  });
}
