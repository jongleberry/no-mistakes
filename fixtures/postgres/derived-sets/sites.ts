import { query } from '@example/db'

declare const id: number
declare function renamed(table: string): string
let outer = 'a_votes'

const BASE = [
  { voteTable: 'a_votes', entityIdColumn: 'a_id', live: true },
  { voteTable: 'b_votes', entityIdColumn: 'b_id', live: false },
] as const
const CALL_BASE = [{ voteTable: 'a_votes', entityIdColumn: 'a_id', live: true }] as const
const RELATIONS = [{ name: 'topic', election: true }, { name: 'feed', election: false }] as const

// Shape A: sets derived with pure array methods.
export const TABLES = [
  ...BASE.map(c => ({ table: c.voteTable, entityColumn: c.entityIdColumn })),
  ...RELATIONS.flatMap(r => (r.election ? [{ table: `${r.name}_relation_votes`, entityColumn: 'entity_relation_id' as const }] : [])),
]
for (const { table, entityColumn } of TABLES) await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])

const LIVE = [...BASE.filter(c => c.live).map(c => ({ table: c.voteTable, entityColumn: c.entityIdColumn }))]
for (const { table, entityColumn } of LIVE) await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])

const NAMED = [...RELATIONS.map(r => ({ table: `${r.name}_relation_votes`, entityColumn: r.election ? 'entity_relation_id' : 'entity_relation_id' }))]
for (const { table, entityColumn } of NAMED) await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])

// Shape B: find by a string parameter, a guard, then destructuring or member access.
const LOOKUP = [
  ...BASE.map(c => ({ table: c.voteTable, entityColumn: c.entityIdColumn })),
  ...RELATIONS.flatMap(r => (r.election ? [{ table: `${r.name}_relation_votes`, entityColumn: 'entity_relation_id' as const }] : [])),
]
export async function throwThenDestructure(voteTable: string) {
  const config = LOOKUP.find(c => c.table === voteTable)
  if (!config) throw new RangeError(`Unknown table: ${voteTable}`)
  const { table, entityColumn } = config
  await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])
}
export async function throwThenMember(voteTable: string) {
  const config = LOOKUP.find(c => c.table === voteTable)
  if (!config) throw new RangeError(`Unknown table: ${voteTable}`)
  await query(`SELECT old.id FROM ${config.table} old WHERE old.${config.entityColumn} = $1`, [id])
}
export async function returnThenDestructure(voteTable: string) {
  const config = LOOKUP.find(c => c.table === voteTable)
  if (!config) return
  const { table, entityColumn } = config
  await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])
}
export async function returnThenMember(voteTable: string) {
  const config = LOOKUP.find(c => c.table === voteTable)
  if (!config) return
  await query(`SELECT old.id FROM ${config.table} old WHERE old.${config.entityColumn} = $1`, [id])
}

// An exported array can be changed by an importer before a function runs.
export async function exportedStaysUnproven(voteTable: string) {
  const config = TABLES.find(c => c.table === voteTable)
  if (!config) return
  const { table, entityColumn } = config
  await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])
}

// Abstentions: each names the callback that is not pure.
const CALLED = [...CALL_BASE.map(c => ({ table: renamed(c.voteTable), entityColumn: c.entityIdColumn }))]
for (const { table, entityColumn } of CALLED) await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])
const MUTABLE = [...BASE.map(c => ({ table: outer, entityColumn: c.entityIdColumn }))]
for (const { table, entityColumn } of MUTABLE) await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])
const BLOCK = [...CALL_BASE.map(c => { outer = c.voteTable; return { table: c.voteTable, entityColumn: c.entityIdColumn } })]
for (const { table, entityColumn } of BLOCK) await query(`SELECT old.id FROM ${table} old WHERE old.${entityColumn} = $1`, [id])

// More than 64 members stays over the cap, however it is built.
const NINE = ['t1', 't2', 't3', 't4', 't5', 't6', 't7', 't8', 't9']
const BIG = [
  ...NINE.map(t => t), ...NINE.map(t => t), ...NINE.map(t => t), ...NINE.map(t => t),
  ...NINE.map(t => t), ...NINE.map(t => t), ...NINE.map(t => t), ...NINE.map(t => t),
]
for (const t of BIG) await query(`SELECT 1 FROM ${t} LIMIT 1`)
