import { beginTransaction, type TransactionQuery } from '@example/db';

declare function consume(input: unknown): void;

export async function nestedQueryOptions() {
  await beginTransaction(async (tx: TransactionQuery) => {
    consume(tx.query('SELECT 1', { transaction: tx }));
    await tx.query('SELECT id FROM nested_options');
  });
}

export async function directOpaqueReceiver() {
  await beginTransaction(async (tx: TransactionQuery) => {
    consume(tx);
    await tx.query('SELECT id FROM direct_opaque');
  });
}
