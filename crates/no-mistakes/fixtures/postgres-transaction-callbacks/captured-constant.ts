import { beginTransaction, sql, type TransactionQuery } from '@example/db';
export async function run(id: string) {
  const statement = sql`SELECT id FROM items WHERE id = ${id} FOR UPDATE`;
  await beginTransaction(async (tx: TransactionQuery) => {
    await tx.query(statement);
    await tx.query(sql`UPDATE items SET count = 1 WHERE id = ${id}`);
  });
}
