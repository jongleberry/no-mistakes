import { sql, type TransactionQuery } from '@app/db'
import type { LedgerOptions } from './load-account.mts'

export async function trimExpired(id: string, options: LedgerOptions = {}) {
  if (!options.query) return
  await options.query.query(sql`DELETE FROM ledger_entries WHERE ledger_id = ${id}`)
}

export async function trimExpiredAlias(id: string, options: LedgerOptions = {}) {
  const q = options.query
  if (!q) return
  await q.query(sql`DELETE FROM ledger_entries WHERE ledger_id = ${id}`)
}
