import { write } from '@example/db'

const TABLES = ['alpha_rows', 'beta_rows', 'gamma_rows'] as const
type Table = (typeof TABLES)[number]

export function update(table: Table, ids: readonly string[]) {
  return write(`UPDATE ${table} AS entity SET updated_at = NOW()
    WHERE entity.id = ANY($1::uuid[])
    ${table === 'alpha_rows' ? 'AND entity.deleted_at IS NULL' : ''}
    RETURNING entity.id`, [ids])
}
