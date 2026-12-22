import type { TxQuery } from '@db/client'
import { PREFIX, SUMMARY_CTE } from './fragments.mts'

const alias = 't'
const cols = ['id', 'label'] as const

export function joinUnshadowedModuleConst(query: TxQuery) {
  const selectList = cols.map(c => `${alias}.${c}`).join(', ')
  return query(`SELECT ${selectList} FROM ledgers t`, [])
}

export function joinBlockUnshadowedModuleConst(query: TxQuery) {
  {
    const unrelated = 'x'
    const selectList = cols.map(c => `${alias}.${c}`).join(', ')
    return query(`SELECT ${selectList} FROM ledgers t`, [unrelated])
  }
}

export function joinCallbackParamShadowsModuleConst(query: TxQuery) {
  const selectList = cols.map(alias => `t.${alias}`).join(', ')
  return query(`SELECT ${selectList} FROM ledgers t`, [])
}

const tables64 = [
  't00', 't01', 't02', 't03', 't04', 't05', 't06', 't07',
  't08', 't09', 't10', 't11', 't12', 't13', 't14', 't15',
  't16', 't17', 't18', 't19', 't20', 't21', 't22', 't23',
  't24', 't25', 't26', 't27', 't28', 't29', 't30', 't31',
  't32', 't33', 't34', 't35', 't36', 't37', 't38', 't39',
  't40', 't41', 't42', 't43', 't44', 't45', 't46', 't47',
  't48', 't49', 't50', 't51', 't52', 't53', 't54', 't55',
  't56', 't57', 't58', 't59', 't60', 't61', 't62', 't63',
] as const

const plans64 = tables64.map(table => ({
  table,
  cteTail: table === 't00' ? `)${SUMMARY_CTE}` : ')',
}))

export function expand64MembersWithImportedConst(query: TxQuery, name: string) {
  const plan = plans64.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ${plan.table} WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const deferredKeyPlans = [
  { table: `${PREFIX}bins`, col: 'bin_id' },
  { table: 'shelves', col: 'shelf_id' },
] as const

export function unionKeyDeferredRowClean(query: TxQuery, key: 'app_bins' | 'shelves') {
  const plan = deferredKeyPlans.find(entry => entry.table === key)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT ${plan.col} FROM ${plan.table}`, [])
}

const cleanSources = [{ table: 'ledgers' }, { table: 'catalogs' }] as const
const cleanDerivedWithOpaqueRef = [
  ...cleanSources.map(s => ({ table: s.table, ref: s ?? s })),
]

export function opaqueFieldNoWriteClean(query: TxQuery, name: string) {
  const row = cleanDerivedWithOpaqueRef.find(entry => entry.table === name)
  if (!row) throw new Error('unknown row')
  return query(`SELECT count(*) FROM ${row.table}`, [])
}

const bins = ['bins', 'shelves'] as const
const literalGuardPlans = bins.map(table => ({
  table,
  flag: table === 'bins' ? 'no' : 'yes',
}))

export function literalGuardOnClosedFieldClean(query: TxQuery, name: string) {
  const plan = literalGuardPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  if (plan.flag === 'yes') {
    return query(`SELECT count(*) FROM ${plan.table}`, [])
  }
  return null
}
