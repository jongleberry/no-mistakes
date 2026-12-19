import { query } from '@example/db'

export const TARGETS = [
  { table: 'alpha_rows', column: 'alpha_id' },
  { table: 'beta_rows', column: 'beta_id' },
  { table: 'gamma_rows', column: 'gamma_id' },
] as const

type TableName = 'alpha_rows' | 'beta_rows' | 'gamma_rows'

export async function page(tableName: TableName, otherName: TableName) {
  const target = TARGETS.find(entry => entry.table === tableName)
  if (!target) throw new Error(tableName)
  const other = TARGETS.find(entry => entry.table === otherName)
  if (!other) throw new Error(otherName)
  await query(`SELECT ${other.column} FROM ${target.table} LIMIT 1 OFFSET 1`)
}
