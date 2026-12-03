import { beginTransaction } from "@example/db";
export async function updateDifferentRow() {
  const tx = await beginTransaction();
  await tx.query(`SELECT id FROM items WHERE id = $1 FOR NO KEY UPDATE`, ["locked"]);
  await tx.query(`UPDATE items SET value = 1 WHERE id = $1`, ["written"]);
}
