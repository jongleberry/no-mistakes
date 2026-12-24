import { query } from '@app/db'
import sql from 'sql-template-strings'

export async function run(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  return await Promise.all([
    query(sql`SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`),
    query(sql`SELECT id FROM payouts WHERE id = ${id} FOR UPDATE`),
  ])
}
