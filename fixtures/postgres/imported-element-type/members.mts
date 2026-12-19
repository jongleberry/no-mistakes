import { query } from '@example/db'
import { TABLES } from './tables.mjs'

const batchTables = TABLES.filter(table => table !== 'skipped_rows')
type BatchTable = (typeof batchTables)[number]

export function page(table: BatchTable) {
  return query(`SELECT id FROM ${table} OFFSET 1`)
}
