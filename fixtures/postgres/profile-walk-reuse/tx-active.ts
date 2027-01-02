import { beginTransaction, query } from "@data-stores/psql";

export async function updateItem(id: string) {
  return beginTransaction(async (tx) => {
    await tx.query("SELECT id FROM items WHERE id = $1 FOR UPDATE", [id]);
    await query("UPDATE items SET id = $1 WHERE id = $1", [id]);
  });
}
