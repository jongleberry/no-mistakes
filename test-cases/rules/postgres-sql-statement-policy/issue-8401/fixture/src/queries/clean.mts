import type { TransactionQuery } from '@example/db';
import defaultTables, {
  aliasedExport,
  flatTables,
  namedLocal,
  satisfiedTables,
  tables,
  tables as registry,
} from '../records/tables.mts';
import * as ns from '../records/tables.mts';
import {
  deepTables,
  forwardedFlat,
  renamedTables,
  tables as barrelTables,
} from '../records/barrel.mts';

type Provider = 'alpha' | 'beta';

export function namedImport(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = tables[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function aliasedImport(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = registry[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function namespaceImport(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = ns.tables[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function reexportedImports(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const a = barrelTables[provider];
  const b = renamedTables[provider];
  const c = deepTables[provider];
  const d = namedLocal[provider];
  const e = aliasedExport[provider];
  const f = defaultTables[provider];
  query(`SELECT 1 FROM ${a.table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${b.table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${c.meta.table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${d.table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${e.table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${f.table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${forwardedFlat[provider]} WHERE user_id = $1`, ['id']);
}

export function directAndFlat(query: TransactionQuery, provider: 'alpha' | 'beta') {
  query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${ns.tables[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${flatTables[provider]} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${ns.flatTables[provider]} WHERE user_id = $1`, ['id']);
}

export function correlatedFields(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = tables[provider];
  return query(`SELECT ${config.idCol} FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function typeAliasAndSatisfies(query: TransactionQuery, provider: Provider) {
  const config = satisfiedTables[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}
