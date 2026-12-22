import type { TransactionQuery } from '@example/db';
import {
  arrayRec,
  assignRec,
  callArgRec,
  callStaticRec,
  closureRec,
  crossAliasRec as aliasReader,
  crossAliasRec as writable,
  ctorArgRec,
  nsWrittenRec,
  propRec,
  returnRec,
  spreadRec,
  throwRec,
  yieldRec,
} from '../records/escape_targets.mts';
import * as escNs from '../records/escape_targets.mts';
import { reexportedCrossAlias } from '../records/escape_barrel.mts';
import * as wholeNs from '../records/ns_barrel_reexport.mts';
import { wholeNsRec } from '../records/ns_barrel_escape.mts';

declare function mutate(value: unknown): void;
declare class Box { constructor(value: unknown); }

export function localAndImportedCallArg(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  mutate(local[provider]);
  mutate(callArgRec[provider]);
  mutate(callStaticRec.alpha);
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${callArgRec[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${callStaticRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function localAndImportedCtorArg(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  new Box(local[provider]);
  new Box(ctorArgRec[provider]);
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${ctorArgRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function localAndImportedReturn(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${returnRec[provider].table} WHERE user_id = $1`, ['id']);
  return provider === 'alpha' ? local[provider] : returnRec[provider];
}

export function localAndImportedThrow(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  try { throw local[provider]; } catch { /* ignored */ }
  try { throw throwRec[provider]; } catch { /* ignored */ }
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${throwRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function* localAndImportedYield(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  yield local[provider];
  yield yieldRec[provider];
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${yieldRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function localAndImportedAssign(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  let slot: unknown;
  slot = local[provider];
  slot = assignRec[provider];
  mutate(slot);
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${assignRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function localAndImportedProperty(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  const w1 = { item: local[provider] };
  const w2 = { item: propRec[provider] };
  mutate(w1);
  mutate(w2);
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${propRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function localAndImportedArray(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  const w1 = [local[provider]];
  const w2 = [arrayRec[provider]];
  mutate(w1);
  mutate(w2);
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${arrayRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function localAndImportedSpread(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  const w1 = { ...local[provider] };
  const w2 = { ...spreadRec[provider] };
  mutate(w1);
  mutate(w2);
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${spreadRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function localAndImportedClosure(query: TransactionQuery, provider: 'alpha' | 'beta') {
  const local = { alpha: { table: 'alpha_accounts' }, beta: { table: 'beta_accounts' } } as const;
  const f1 = () => local[provider];
  const f2 = () => closureRec[provider];
  mutate(f1);
  mutate(f2);
  query(`SELECT 1 FROM ${local[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${closureRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function namespaceEscapes(query: TransactionQuery, provider: 'alpha' | 'beta') {
  mutate(escNs.nsWholeRec);
  mutate(escNs.nsMemberRec[provider]);
  query(`SELECT 1 FROM ${escNs.nsWholeRec[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${escNs.nsMemberRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function crossAliasWrites(query: TransactionQuery, provider: 'alpha' | 'beta') {
  (writable as { alpha: { table: string } }).alpha.table = 'evil';
  (escNs.nsWrittenRec as { alpha: { table: string } }).alpha.table = 'evil';
  query(`SELECT 1 FROM ${aliasReader[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${escNs.crossAliasRec[provider].table} WHERE user_id = $1`, ['id']);
  query(`SELECT 1 FROM ${reexportedCrossAlias[provider].table} WHERE user_id = $1`, ['id']);
  return query(`SELECT 1 FROM ${nsWrittenRec[provider].table} WHERE user_id = $1`, ['id']);
}

export function wholeNamespaceEscape(query: TransactionQuery, provider: 'alpha' | 'beta') {
  mutate(wholeNs);
  return query(`SELECT 1 FROM ${wholeNsRec[provider].table} WHERE user_id = $1`, ['id']);
}
