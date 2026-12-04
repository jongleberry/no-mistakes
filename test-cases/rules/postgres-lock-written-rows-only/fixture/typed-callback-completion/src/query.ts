import { beginTransaction, type TransactionQuery } from '@example/db';

export async function discarded() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await tx.query('SELECT id FROM items WHERE id = 1 FOR UPDATE');
    tx.query('UPDATE items SET value = 1 WHERE id = 1');
  });
}

export async function awaited() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await tx.query('SELECT id FROM items WHERE id = 2 FOR UPDATE');
    await tx.query('UPDATE items SET value = 1 WHERE id = 2');
  });
}

declare const pool: TransactionQuery;

async function lockAfter(_ignored: unknown, tx: TransactionQuery) {
  await tx.query('SELECT id FROM items WHERE id = 3 FOR UPDATE');
}

async function lockBefore(tx: TransactionQuery, _ignored: unknown) {
  await tx.query('SELECT id FROM items WHERE id = 4 FOR UPDATE');
}

export async function receiverAfterReassignment() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await tx.query('UPDATE items SET value = 1 WHERE id = 3');
    await lockAfter((tx = pool), tx);
  });
}

export async function receiverBeforeReassignment() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await tx.query('UPDATE items SET value = 1 WHERE id = 4');
    await lockBefore(tx, (tx = pool));
  });
}

export async function returned() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await tx.query('SELECT id FROM items WHERE id = 5 FOR UPDATE');
    return tx.query('UPDATE items SET value = 1 WHERE id = 5');
  });
}
