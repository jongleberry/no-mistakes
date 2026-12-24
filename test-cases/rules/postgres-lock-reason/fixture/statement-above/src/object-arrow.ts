import { query } from '@app/db'
import sql from 'sql-template-strings'

// lock-reason: prevents: double refund; writer: refund worker
export const refunds = {
  table: 'refunds',
  claim: (id: string) =>
    query(sql`SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`),
}
