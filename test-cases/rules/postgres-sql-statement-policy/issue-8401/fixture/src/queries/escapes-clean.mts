import type { TransactionQuery } from '@example/db';
import { tables } from '../records/tables.mts';
import * as ns from '../records/tables.mts';

declare function log(value: string): void;
declare class Box { constructor(value: string); }

const localTables = {
  alpha: { table: 'alpha_accounts' },
  beta: { table: 'beta_accounts' },
} as const;

export function callArgStringTwins(query: TransactionQuery, provider: 'alpha' | 'beta') {
  log(localTables[provider].table);
  log(tables[provider].table);
  log(tables.alpha.table);
  log(ns.tables[provider].table);
  query(`SELECT 1 FROM ${localTables[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${ns.tables[provider].table} WHERE user_id = $1`, ['id']);
}

export function ctorArgStringTwins(query: TransactionQuery, provider: 'alpha' | 'beta') {
  new Box(localTables[provider].table);
  new Box(tables[provider].table);
  query(`SELECT 1 FROM ${localTables[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
}

export function returnStringTwins(query: TransactionQuery, provider: 'alpha' | 'beta') {
  query(`SELECT 1 FROM ${localTables[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
  return provider === 'alpha' ? localTables[provider].table : tables[provider].table;
}

export function throwStringTwins(query: TransactionQuery, provider: 'alpha' | 'beta') {
  try { throw localTables[provider].table; } catch { /* ignored */ }
  try { throw tables[provider].table; } catch { /* ignored */ }
  query(`SELECT 1 FROM ${localTables[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
}

export function* yieldStringTwins(query: TransactionQuery, provider: 'alpha' | 'beta') {
  yield localTables[provider].table;
  yield tables[provider].table;
  query(`SELECT 1 FROM ${localTables[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
}

export function storedStringTwins(query: TransactionQuery, provider: 'alpha' | 'beta') {
  let slot = '';
  slot = localTables[provider].table;
  slot = tables[provider].table;
  const objLocal = { item: localTables[provider].table };
  const objImported = { item: tables[provider].table };
  const arrLocal = [localTables[provider].table];
  const arrImported = [tables[provider].table];
  const spreadLocal = { ...{ t: localTables[provider].table } };
  const spreadImported = { ...{ t: tables[provider].table } };
  const fnLocal = () => localTables[provider].table;
  const fnImported = () => tables[provider].table;
  log(slot + objLocal.item + objImported.item + arrLocal[0] + arrImported[0] + spreadLocal.t + spreadImported.t + fnLocal() + fnImported());
  query(`SELECT 1 FROM ${localTables[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
}
