import { query } from '@app/db'
import sql from 'sql-template-strings'

function statement(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return sql`/* target */
    SELECT id FROM refunds WHERE id = ${id}`.append(sql` FOR SHARE`)
}
export const run = (id: string) => query(statement(id))
