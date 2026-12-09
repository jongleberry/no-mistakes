import { beginTransaction, type TransactionQuery } from '@example/db';
import { lock } from './helpers';

export async function inlineOptions() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await lock({ transaction: tx });
    await tx.query('SELECT id FROM inline_option_helpers');
  });
}
