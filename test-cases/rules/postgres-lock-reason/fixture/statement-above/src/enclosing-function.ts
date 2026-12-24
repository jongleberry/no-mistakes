import { query } from '@app/db'
import sql from 'sql-template-strings'

// lock-reason: prevents: double refund; writer: refund worker
export async function run(id: string) {
  return await query(sql`
    SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)
}
