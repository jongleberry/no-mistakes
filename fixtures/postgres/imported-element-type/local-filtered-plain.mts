import { read } from '@example/db'

const TABLES = ['alpha_rows', 'beta_rows', 'skipped_rows'] as const
const batchTables = TABLES.filter(table => table !== 'skipped_rows')
type BatchTable = (typeof batchTables)[number]

export function load(table: BatchTable) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
