import type { TransactionQuery } from '@example/db';
import {
  annotatedRecord,
  arrayValueRecord,
  computedKeyRecord,
  mutableRecord,
  mutatedInExporter,
  nonLiteralValueRecord,
  partialFieldRecord,
  reassignedRecord,
  spreadRecord,
  widenedValueRecord,
} from '../records/counterexamples.mts';
import { tables } from '../records/tables.mts';
import { tables as escapedTables } from '../records/tables.mts';
import { tables as writtenTables } from '../records/tables.mts';
import { missingTables } from '../records/does-not-exist.mts';

declare function runtimeProvider(): 'alpha' | 'beta';
declare function mutate(value: unknown): void;

export function fromMutable(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = mutableRecord[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function fromAnnotated(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = annotatedRecord[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function fromSpread(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = spreadRecord[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function fromReassignedExport(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = reassignedRecord[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function fromMutatedExporter(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = mutatedInExporter[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function mutatedLocalConfig(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = tables[provider];
  (config as { table: string }).table = 'evil';
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function escapedLocalConfig(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const config = tables[provider];
  mutate(config);
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function escapedImportedRecord(query: TransactionQuery, provider: 'alpha' | 'beta') {
  mutate(escapedTables);
  const config = escapedTables[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function writtenImportedRecord(query: TransactionQuery, provider: 'alpha' | 'beta') {
  (writtenTables as { alpha: { table: string } }).alpha.table = 'evil';
  const config = writtenTables[provider];
  return query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
}

export function reassignedLocalAndParam(query: TransactionQuery, provider: 'alpha' | 'beta') {
  let config = tables[provider];
  config = tables.beta;
  query(`SELECT 1 FROM ${config.table} WHERE user_id = $1`, ['id']);
  provider = runtimeProvider();
  const next = tables[provider];
  return query(`SELECT 1 FROM ${next.table} WHERE user_id = $1`, ['id']);
}

export function nonFiniteKeys(
  query: TransactionQuery,
  open: string,
  semiOpen: 'alpha' | string,
  optional?: 'alpha' | 'beta',
  withDefault: 'alpha' | 'beta' = runtimeProvider(),
) {
  query(`SELECT 1 FROM ${tables[open].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${tables[semiOpen].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${tables[optional!].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${tables[withDefault].table} WHERE user_id = $1`, ['id']);
}

export function incompleteUnionCoverage(
  query: TransactionQuery,
  provider: 'alpha' | 'beta' | 'gamma',
  two: 'alpha' | 'beta',
) {
  const missingKey = tables[provider];
  const partial = partialFieldRecord[two];
  const dynamic = nonLiteralValueRecord[two];
  query(`SELECT 1 FROM ${missingKey.table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${(partial as { table: string }).table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${dynamic.table} WHERE user_id = $1`, ['id']);
}

export function unrecognizedForms(
  query: TransactionQuery,
  provider: 'alpha' | 'beta',
  tables: Record<'alpha' | 'beta', { table: string }>,
) {
  query(`SELECT 1 FROM ${widenedValueRecord[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${computedKeyRecord[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${arrayValueRecord[provider]} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${tables[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${missingTables[provider].table} WHERE user_id = $1`, ['id']);
}
