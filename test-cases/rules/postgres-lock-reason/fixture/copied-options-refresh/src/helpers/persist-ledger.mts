import { query as defaultQuery, sql, type TransactionQuery } from '@app/db'
import type { LedgerOptions } from './load-account.mts'

export async function persistLedger(
  row: unknown,
  options: LedgerOptions = {},
) {
  await defaultQuery(sql`UPDATE ledgers SET synced = true WHERE id = ${row}`, options)
}

export async function persistLedgerDestructured(
  row: unknown,
  { query = defaultQuery }: { query?: TransactionQuery; capture?: boolean } = {},
) {
  await query(sql`UPDATE ledgers SET synced = true WHERE id = ${row}`)
}
