import { read } from '@example/db'

const TABLES = ['alpha_rows', 'skipped_rows'] as const
const kept = TABLES.filter(table => table !== 'skipped_rows')

export function load(table: (typeof kept)[number]) {
  return read(`SELECT id FROM ${table} ORDER BY id LIMIT 1`)
}
