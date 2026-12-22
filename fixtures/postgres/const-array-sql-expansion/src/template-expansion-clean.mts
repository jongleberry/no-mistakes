import type { TxQuery } from '@db/client'
import { EXTRA_FILTER, REEXPORTED_CTE, SUMMARY_CTE } from './fragments.mts'

declare function formatLabel(value: string): string

const LOCAL_CTE = `, local_summary AS (
  SELECT count(*) FROM purged
)`
export const EXPORTED_LOCAL_CTE = `, exported_summary AS (
  SELECT count(*) FROM purged
)`

const bins = ['bins', 'shelves'] as const

const localConstPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${LOCAL_CTE}` : ')',
}))

export function expandLocalConst(query: TxQuery, name: string) {
  const plan = localConstPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  const { table, cteTail } = plan
  return query(
    `WITH purged AS (DELETE FROM ${table} WHERE id = $1 RETURNING id${cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const exportedLocalConstPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${EXPORTED_LOCAL_CTE}` : ')',
}))

export function expandExportedLocalConst(query: TxQuery, name: string) {
  const plan = exportedLocalConstPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ${plan.table} WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const importedConstPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${SUMMARY_CTE}` : ')',
}))

export function expandImportedConst(query: TxQuery, name: string) {
  const plan = importedConstPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  const { table, cteTail } = plan
  return query(
    `WITH purged AS (DELETE FROM ${table} WHERE id = $1 RETURNING id${cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const reexportedConstPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${REEXPORTED_CTE}` : ')',
}))

export function expandReexportedConst(query: TxQuery, name: string) {
  const plan = reexportedConstPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ${plan.table} WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const emptyClausePlans = bins.map(table => ({
  table,
  suffix: table === 'bins' ? ', summary AS (SELECT 1)' : '',
  filter: table === 'bins' ? EXTRA_FILTER : '',
}))

export function expandEmptyOptionalClause(query: TxQuery, name: string) {
  const plan = emptyClausePlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  const { table, suffix, filter } = plan
  return query(
    `WITH purged AS (DELETE FROM ${table} WHERE id = $1 ${filter} RETURNING id)${suffix} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const partialStringSourcePlans = bins.map(table => ({
  table,
  label: formatLabel(table),
}))

export function expandUnreadOpaqueFieldStringSource(query: TxQuery, name: string) {
  const plan = partialStringSourcePlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT count(*) FROM ${plan.table}`, [])
}

const baseRows = [
  { table: 'parcels', active: true },
  { table: 'crates', active: false },
] as const

const partialObjectSourcePlans = baseRows.map(row => ({
  table: row.table,
  fallback: row.active ?? false,
}))

export function expandUnreadOpaqueFieldObjectSource(query: TxQuery, name: string) {
  const plan = partialObjectSourcePlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT count(*) FROM ${plan.table}`, [])
}

const nestedGroups = [
  { prefix: 'parcel', suffixes: ['_items', '_logs'] },
  { prefix: 'crate', suffixes: ['_items'] },
] as const

const nestedFilterSides = [
  { suffix: '_active', enabled: true },
  { suffix: '_disabled', enabled: false },
] as const

const nestedFieldPlans = nestedGroups.flatMap(group =>
  group.suffixes.map(suffix => ({ table: `${group.prefix}${suffix}` })),
)

export function expandNestedCallbackFieldArray(query: TxQuery, name: string) {
  const plan = nestedFieldPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT count(*) FROM ${plan.table}`, [])
}

const nestedOuterPlans = bins.flatMap(bin =>
  nestedFilterSides
    .filter(side => side.enabled)
    .map(side => ({ table: `${bin}${side.suffix}`, col: `${bin}_id` })),
)

export function expandNestedOuterCallbackArray(query: TxQuery, name: string) {
  const plan = nestedOuterPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT ${plan.col} FROM ${plan.table}`, [])
}
