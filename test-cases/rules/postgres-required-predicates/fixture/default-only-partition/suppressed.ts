import { query, sql } from '@example/db'

export async function readEvents(accountId: string) {
  await query(sql`
    -- no-mistakes-disable-next-line postgres-required-predicates: legacy account lookup
    SELECT id FROM events WHERE account_id = ${accountId}
  `)
}
