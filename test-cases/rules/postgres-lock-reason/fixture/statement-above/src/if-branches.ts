import { query } from '@app/db'
import sql from 'sql-template-strings'

export async function run(id: string, payout: boolean) {
  // lock-reason: prevents: double refund; writer: refund worker
  if (payout) {
    await query(sql`SELECT id FROM payouts WHERE id = ${id} FOR UPDATE`)
  } else {
    await query(sql`SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)
  }
}
