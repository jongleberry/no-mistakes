import { beginTransaction, sql, type TransactionQuery } from "@example/db";

export async function run() {
  await beginTransaction(async (tx: TransactionQuery) => {
    const id = 42;
    const lock = sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`;
    const write = sql`UPDATE items SET count = 1 WHERE id = ${id}`;
    await tx.query(lock);
    await tx.query(write);
  });
}
