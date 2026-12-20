import { write } from '@example/db'
import { WRITE_TABLES } from '../shared/indexed-write-tables.mjs'

const kept = WRITE_TABLES.filter(table => table !== 'skipped_rows')
type Kept = (typeof kept)[number]

export function updateWritten(table: Kept, ids: readonly string[]) {
  return write(`UPDATE ${table} SET updated_at = NOW() WHERE id = ANY($1::uuid[]) RETURNING id`, [ids])
}
