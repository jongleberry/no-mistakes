import { createExecutor } from '@example/db';

const db = createExecutor();

export async function placeOrder(ids: string[]) {
  await db.query('SELECT id FROM orders WHERE id = ANY($1) FOR UPDATE', [ids]);
}

export async function readTable(table: string) {
  await db.query(`SELECT id FROM ${table}`);
}
