import type { TransactionQuery } from '@example/db';

export async function writeImported(id: string, query: TransactionQuery) {
  await query('UPDATE orders SET state = 1 WHERE id = $1', [id]);
}

export async function lockImported(id: string, query: TransactionQuery) {
  await query('SELECT id FROM accounts WHERE id = $1 FOR UPDATE', [id]);
}
