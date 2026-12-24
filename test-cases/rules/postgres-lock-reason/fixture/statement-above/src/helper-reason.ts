import { query } from '@app/db'
import sql from 'sql-template-strings'
import { memberSql } from './access'

function statement(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return sql`/* target */
    SELECT id
    FROM refunds r
    WHERE id = ${id} AND (r.a = 1 OR EXISTS (`.append(
    memberSql({
      owner: sql`${id}`,
      subject: sql`r.subject_id`,
    }),
  ).append(sql` FOR SHARE OF m NOWAIT))
    LIMIT 1`)
}
export const run = (id: string) => query(statement(id))
