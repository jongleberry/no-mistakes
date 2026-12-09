import { beginTransaction, pool, transaction, type TransactionQuery } from '@example/db';
import { importedLock } from './helpers';

function localLock(_first: unknown, execute: (sql: string) => Promise<void>) {
  return execute('SELECT id FROM users WHERE id = 7 FOR UPDATE');
}

export async function localReceiverReassigned() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await localLock((tx = pool, 0), tx);
  });
}

export async function importedReceiverReassigned() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await importedLock((tx = pool, 0), tx);
  });
}

export async function importedReceiverCapturedBeforeReassignment() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await importedLock(tx, (tx = pool, 0));
  });
}

function memberLock(_first: unknown, execute: (sql: string) => Promise<void>) {
  return execute('SELECT id FROM members WHERE id = 7 FOR UPDATE');
}

export async function localMemberReceiverReassigned() {
  await beginTransaction(async (tx: TransactionQuery) => {
    await memberLock((tx = pool, 0), tx.query);
  });
}
