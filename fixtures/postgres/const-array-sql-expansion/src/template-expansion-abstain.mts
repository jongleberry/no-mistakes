import type { TxQuery } from '@db/client'
import { MUTABLE_CTE, SUMMARY_CTE } from './fragments.mts'

declare function formatLabel(value: unknown): string

const bins = ['bins', 'shelves'] as const

let mutableLocalCte = ', mutable_local AS (SELECT 1)'
const mutableLocalPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${mutableLocalCte}` : ')',
}))

export function abstainMutableLocalConst(query: TxQuery, name: string) {
  const plan = mutableLocalPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ${plan.table} WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const mutableImportedPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${MUTABLE_CTE}` : ')',
}))

export function abstainMutableImportedConst(query: TxQuery, name: string) {
  const plan = mutableImportedPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ${plan.table} WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const mutatedDerivedPlans = bins.map(table => ({
  table,
  cteTail: table === 'bins' ? `)${SUMMARY_CTE}` : ')',
}))
mutatedDerivedPlans.push({ table: 'extra', cteTail: ')' })

export function abstainMutatedDerivedArray(query: TxQuery, name: string) {
  const plan = mutatedDerivedPlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(
    `WITH purged AS (DELETE FROM ${plan.table} WHERE id = $1 RETURNING id${plan.cteTail} SELECT count(*) FROM purged`,
    ['1'],
  )
}

const partialStringSourcePlans = bins.map(table => ({
  table,
  label: formatLabel(table),
}))

export function abstainReadOpaqueField(query: TxQuery, name: string) {
  const plan = partialStringSourcePlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT ${plan.label} FROM ${plan.table}`, [])
}

const objectSource = [
  { table: 'parcels' },
  { table: 'crates' },
] as const

const effectfulObjectSourcePlans = objectSource.map(row => ({
  table: row.table,
  label: formatLabel(row),
}))

export function abstainEffectfulObjectSource(query: TxQuery, name: string) {
  const plan = effectfulObjectSourcePlans.find(entry => entry.table === name)
  if (!plan) throw new Error('unknown plan')
  return query(`SELECT count(*) FROM ${plan.table}`, [])
}

const emptyTableNames = ['bins', ''] as const

export function abstainEmptyTableIdentifier(query: TxQuery, name: string) {
  const table = emptyTableNames.find(entry => entry === name)
  if (!table) throw new Error('unknown table')
  return query(`SELECT id FROM ${table} WHERE id = $1 FOR UPDATE`, ['1'])
}
