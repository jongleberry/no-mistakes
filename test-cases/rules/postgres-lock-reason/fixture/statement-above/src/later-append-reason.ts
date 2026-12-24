import { query } from '@app/db'
import sql from 'sql-template-strings'

export function run(id: string) {
  const statement = sql`
    SELECT id FROM refunds WHERE id = ${id}`
  // lock-reason: prevents: double refund; writer: refund worker
  statement.append(sql` FOR UPDATE`)
  return query(statement)
}
