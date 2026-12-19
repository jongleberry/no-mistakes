import { query } from '@example/db'
import { TABLES } from './tables.mjs'

const keptTables = TABLES.filter(table => table !== 'skipped_rows')
type KeptTable = (typeof keptTables)[number]

export function page(table: KeptTable) {
  return query(`SELECT id FROM ${table} OFFSET 1`)
}
