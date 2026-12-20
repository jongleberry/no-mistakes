import { write } from '@example/db'

const TABLES = ['alpha_rows', 'beta_rows', 'gamma_rows', 'skipped_rows'] as const
const keptTables = TABLES.filter(table => table !== 'skipped_rows')
type KeptTable = (typeof keptTables)[number]

export function update(table: KeptTable, ids: readonly string[]) {
  return write(`UPDATE ${table} AS entity SET updated_at = NOW()
    WHERE entity.id = ANY($1::uuid[])
    ${table === 'alpha_rows' ? 'AND entity.deleted_at IS NULL' : ''}
    RETURNING entity.id`, [ids])
}
