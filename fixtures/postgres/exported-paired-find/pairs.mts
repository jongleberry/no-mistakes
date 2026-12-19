import { query } from '@example/db'

export const TARGETS = [
  { table: 'alpha_rows', membership: 'alpha_id' },
  { table: 'beta_rows', membership: 'beta_id' },
  { table: 'gamma_rows', membership: 'gamma_id' },
] as const

type TableName = 'alpha_rows' | 'beta_rows' | 'gamma_rows'

export async function page(tableName: TableName) {
  const target = TARGETS.find(entry => entry.table === tableName)
  if (!target) throw new Error(tableName)
  await query(`SELECT ${target.membership} FROM ${target.table} LIMIT 1 OFFSET 1`)
}
