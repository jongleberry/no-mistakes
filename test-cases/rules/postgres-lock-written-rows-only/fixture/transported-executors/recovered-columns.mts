import { runWithTransaction, sql } from '@example/db';

export async function compareRecoveredColumns(id: number) {
  await runWithTransaction(async (q) => {
    await q(sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`);
    await q(sql`UPDATE items SET active = true WHERE external_id = ${id}`);
  });
}
