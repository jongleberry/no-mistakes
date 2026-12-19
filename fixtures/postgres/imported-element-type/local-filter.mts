import { write } from '@example/db'

const TABLES = ['alpha_rows', 'beta_rows', 'gamma_rows', 'skipped_rows'] as const
const batchTables = TABLES.filter(table => table !== 'skipped_rows')
type BatchTable = (typeof batchTables)[number]

export function update(table: BatchTable, ids: readonly string[]) {
  return write(`UPDATE ${table} AS entity SET updated_at = NOW()
    WHERE entity.id = ANY($1::uuid[])
    ${table === 'alpha_rows' ? 'AND entity.deleted_at IS NULL' : ''}
    RETURNING entity.id`, [ids])
}
