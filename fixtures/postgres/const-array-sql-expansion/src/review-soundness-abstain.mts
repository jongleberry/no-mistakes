import type { TxQuery } from '@db/client'
import { MUTABLE_PREFIX, SHADOW_IMPORT, SUMMARY_CTE } from './fragments.mts'

const alias = 't'
const cols = ['id', 'label'] as const

export function joinShadowingParamAbstain(query: TxQuery, alias: string) {
  const selectList = cols.map(c => `${alias}.${c}`).join(', ')
  return query(`SELECT ${selectList} FROM ledgers t`, [])
}

export function joinShadowingLocalAbstain(query: TxQuery, dynamicAlias: string) {
  const alias = dynamicAlias
  const selectList = cols.map(c => `${alias}.${c}`).join(', ')
  return query(`SELECT ${selectList} FROM ledgers t`, [])
}

export function joinShadowingImportAbstain(query: TxQuery) {
  const selectList = cols.map(c => `${SHADOW_IMPORT}.${c}`).join(', ')
  return query(`SELECT ${selectList} FROM ledgers s`, [])
}

const tables65 = [
  't00', 't01', 't02', 't03', 't04', 't05', 't06', 't07',
  't08', 't09', 't10', 't11', 't12', 't13', 't14', 't15',
  't16', 't17', 't18', 't19', 't20', 't21', 't22', 't23',
  't24', 't25', 't26', 't27', 't28', 't29', 't30', 't31',
  't32', 't33', 't34', 't35', 't36', 't37', 't38', 't39',
  't40', 't41', 't42', 't43', 't44', 't45', 't46', 't47',
  't48', 't49', 't50', 't51', 't52', 't53', 't54', 't55',
  't56', 't57', 't58', 't59', 't60', 't61', 't62', 't63',
  't64',
] as const

const plans65 = tables65.map(table => ({
  table,
  cteTail: table === 't00' ? `)${SUMMARY_CTE}` : ')',
}))

export function abstain65MembersWithImportedConst(query: TxQuery, name: string) {
  const plan = plans65.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ${plan.table} WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const tables100 = [
  't00', 't01', 't02', 't03', 't04', 't05', 't06', 't07', 't08', 't09',
  't10', 't11', 't12', 't13', 't14', 't15', 't16', 't17', 't18', 't19',
  't20', 't21', 't22', 't23', 't24', 't25', 't26', 't27', 't28', 't29',
  't30', 't31', 't32', 't33', 't34', 't35', 't36', 't37', 't38', 't39',
  't40', 't41', 't42', 't43', 't44', 't45', 't46', 't47', 't48', 't49',
  't50', 't51', 't52', 't53', 't54', 't55', 't56', 't57', 't58', 't59',
  't60', 't61', 't62', 't63', 't64', 't65', 't66', 't67', 't68', 't69',
  't70', 't71', 't72', 't73', 't74', 't75', 't76', 't77', 't78', 't79',
  't80', 't81', 't82', 't83', 't84', 't85', 't86', 't87', 't88', 't89',
  't90', 't91', 't92', 't93', 't94', 't95', 't96', 't97', 't98', 't99',
] as const

const plans100 = tables100.map(table => ({
  table,
  cteTail: table === 't00' ? `)${SUMMARY_CTE}` : ')',
}))

export function abstain100MembersWithImportedConst(query: TxQuery, name: string) {
  const plan = plans100.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ledgers WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const deferredKeyMutablePlans = [
  { table: `${MUTABLE_PREFIX}bins`, col: 'bin_id' },
  { table: 'shelves', col: 'shelf_id' },
] as const

export function unionKeyDeferredRowAbstain(query: TxQuery, key: 'app_bins' | 'shelves') {
  const plan = deferredKeyMutablePlans.find(entry => entry.table === key)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT ${plan.col} FROM ${plan.table}`, [])
}

const sharedSources = [{ table: 'ledgers' }, { table: 'catalogs' }] as const
const derivedWithOpaqueRef = [
  ...sharedSources.map(s => ({ table: s.table, ref: s ?? s })),
]
;(derivedWithOpaqueRef[0] as any).ref.table = 'mutated'

export function writeThroughOpaqueFieldAbstain(query: TxQuery, name: string) {
  const row = sharedSources.find(entry => entry.table === name)
  if (!row) throw new Error('unknown row')
  return query(`SELECT count(*) FROM ${row.table}`, [])
}

declare function dynamicFlag(name: string): string
const bins = ['bins', 'shelves'] as const
const opaqueGuardPlans = bins.map(table => ({
  table,
  flag: table === 'bins' ? dynamicFlag(table) : 'yes',
}))

export function opaqueGuardFieldAbstain(query: TxQuery, name: string) {
  const plan = opaqueGuardPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  if (plan.flag === 'yes') {
    return query(`SELECT count(*) FROM ${plan.table}`, [])
  }
  return null
}

const dupKeyRows = [
  { key: 'x', other: 'no', table: 'ledgers' },
  { key: 'x', other: 'x', table: 'catalogs' },
] as const

export function rowDependentKeyAbstain(query: TxQuery) {
  const row = dupKeyRows.find(e => e.key === e.other)
  if (!row) throw new Error('unknown row')
  return query(`SELECT count(*) FROM ${row.table}`, [])
}

export function rowDependentKeyReversedAbstain(query: TxQuery) {
  const row = dupKeyRows.find(e => e.other === e.key)
  if (!row) throw new Error('unknown row')
  return query(`SELECT count(*) FROM ${row.table}`, [])
}

export function rowDependentDestructuredAbstain(query: TxQuery) {
  const row = dupKeyRows.find(({ key, other }) => key === other)
  if (!row) throw new Error('unknown row')
  return query(`SELECT count(*) FROM ${row.table}`, [])
}

export function selfComparisonKeyAbstain(query: TxQuery) {
  const table = bins.find(e => e === e)
  if (!table) throw new Error('unknown table')
  return query(`SELECT count(*) FROM ${table}`, [])
}
