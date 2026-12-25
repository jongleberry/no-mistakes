import { query } from '@app/db'
import sql from 'sql-template-strings'

function statement(id: string) {
  // lock-reason: a refund worker commits first
  return sql`
    SELECT id FROM refunds WHERE id = ${id} FOR SHARE`
}
export const run = (id: string) => query(statement(id))
