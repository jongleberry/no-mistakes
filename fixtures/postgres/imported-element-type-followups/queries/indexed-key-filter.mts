import { write } from '@example/db'
import { KEY_TABLES } from '../shared/indexed-key-tables.mjs'

const kept = KEY_TABLES.filter(table => table !== 'skipped_rows')
type Kept = (typeof kept)[number]

export function updateDynamicKey(table: Kept, ids: readonly string[]) {
  return write(`UPDATE ${table} SET updated_at = NOW() WHERE id = ANY($1::uuid[]) RETURNING id`, [ids])
}
