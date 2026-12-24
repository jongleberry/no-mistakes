import { beginTransaction, type TransactionQuery } from '@example/db';
import { lockImported } from './helper';

declare const runtimeSql: string;

async function lockOnly(id: string, query: TransactionQuery) {
  await query('SELECT id FROM accounts WHERE id = $1 FOR UPDATE', [id]);
}

async function saveDynamic(id: string, query: TransactionQuery) {
  await query(runtimeSql, [id]);
}

async function saveThroughObject(id: string, client) {
  await client.query('UPDATE orders SET state = 1 WHERE id = $1', [id]);
}

export async function localHelperLeavesRowUnwritten(id: string) {
  await using query = await beginTransaction();
  await lockOnly(id, query); // row-lock-unwritten-relation
}

export async function importedHelperLeavesRowUnwritten(id: string) {
  await using query = await beginTransaction();
  await lockImported(id, query); // row-lock-unwritten-relation
}

export async function aliasLeavesRowUnwritten(id: string) {
  const transaction = await beginTransaction();
  const query = transaction;
  await lockOnly(id, query); // row-lock-unwritten-relation
}

export async function helperWithDynamicSql(id: string) {
  await using query = await beginTransaction();
  await saveDynamic(id, query); // unanalyzable
}

export async function objectHelperGivenQueryFunction(id: string) {
  const tx = await beginTransaction();
  await saveThroughObject(id, tx.query); // unanalyzable
}

declare function makeRunner(): TransactionQuery;

async function lockWithoutTransaction(id: string, query: TransactionQuery) {
  await query('SELECT id FROM ledgers WHERE id = $1 FOR UPDATE', [id]); // unanalyzable
}

export async function unknownFunctionResult(id: string) {
  const query = makeRunner();
  await lockWithoutTransaction(id, query);
}

export async function callerParameter(id: string, query) {
  await lockWithoutTransaction(id, query);
}
