import { read } from '@example/db'

const TABLES = ['alpha_rows', 'beta_rows', 'skipped_rows'] as const
const keptTables = TABLES.filter(table => table !== 'skipped_rows')
type KeptTable = (typeof keptTables)[number]

export function load(table: KeptTable) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
