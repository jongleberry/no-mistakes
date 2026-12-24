import { query } from '@app/db'
import sql from 'sql-template-strings'

function baseLocal(id: string) {
  return sql`SELECT id FROM refunds WHERE id = ${id}`
}
function statement(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return baseLocal(id).append(sql` FOR UPDATE`)
}
export const run = (id: string) => query(statement(id))
