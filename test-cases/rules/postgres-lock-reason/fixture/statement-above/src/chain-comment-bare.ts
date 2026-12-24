import { query } from '@app/db'
import sql from 'sql-template-strings'

function statement(id: string) {
  return sql`
    SELECT id FROM refunds WHERE id = ${id}`
    .append(sql` FOR UPDATE`)
}
export const run = (id: string) => query(statement(id))
