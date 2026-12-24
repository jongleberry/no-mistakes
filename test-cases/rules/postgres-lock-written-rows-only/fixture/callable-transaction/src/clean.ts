import { beginTransaction, type TransactionQuery } from '@example/db';
import { writeImported } from './helper';

async function saveTyped(id: string, query: TransactionQuery) {
  await query('UPDATE orders SET state = 1 WHERE id = $1', [id]);
}

async function saveUntyped(id: string, query) {
  await query('UPDATE orders SET state = 1 WHERE id = $1', [id]);
}

async function saveForwarded(id: string, query: TransactionQuery) {
  await saveTyped(id, query);
}

async function lockThenSave(id: string, query: TransactionQuery) {
  await query('SELECT id FROM orders WHERE id = $1 FOR UPDATE', [id]);
  await query('UPDATE orders SET state = 1 WHERE id = $1', [id]);
}

export async function typedHelper(id: string) {
  await using query = await beginTransaction();
  await saveTyped(id, query);
}

export async function untypedHelper(id: string) {
  await using query = await beginTransaction();
  await saveUntyped(id, query);
}

export async function constBinding(id: string) {
  const query = await beginTransaction();
  await saveTyped(id, query);
}

export async function usingBinding(id: string) {
  using query = beginTransaction();
  await saveTyped(id, query);
}

export async function constAlias(id: string) {
  const transaction = await beginTransaction();
  const query = transaction;
  await saveTyped(id, query);
}

export async function helperWritesLockedRow(id: string) {
  await using query = await beginTransaction();
  await query('SELECT id FROM orders WHERE id = $1 FOR UPDATE', [id]);
  await saveTyped(id, query);
}

export async function forwardedHelperWritesLockedRow(id: string) {
  await using query = await beginTransaction();
  await query('SELECT id FROM orders WHERE id = $1 FOR UPDATE', [id]);
  await saveForwarded(id, query);
}

export async function importedHelperWritesLockedRow(id: string) {
  await using query = await beginTransaction();
  await query('SELECT id FROM orders WHERE id = $1 FOR UPDATE', [id]);
  await writeImported(id, query);
}

export async function helperLocksAndWrites(id: string) {
  await using query = await beginTransaction();
  await lockThenSave(id, query);
}
