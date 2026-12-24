import { query } from '@app/db'
import sql from 'sql-template-strings'

function statement(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return sql`
    SELECT id FROM refunds WHERE id = ${id} FOR SHARE`
}
export const run = (id: string) => query(statement(id))
