import { write } from '@example/db'
import { READ_TABLES } from '../shared/indexed-read-tables.mjs'

const kept = READ_TABLES.filter(table => table !== 'skipped_rows')
type Kept = (typeof kept)[number]

export function updateRead(table: Kept, ids: readonly string[]) {
  return write(`UPDATE ${table} SET updated_at = NOW() WHERE id = ANY($1::uuid[]) RETURNING id`, [ids])
}
