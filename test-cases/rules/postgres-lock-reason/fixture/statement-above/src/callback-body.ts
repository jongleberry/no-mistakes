import { query, transaction } from '@app/db'
import sql from 'sql-template-strings'

export async function run(id: string) {
  // lock-reason: prevents: double refund; writer: refund worker
  await transaction(async () => {
    await query(sql`
      SELECT id FROM refunds WHERE id = ${id} FOR UPDATE`)
  })
}
