import { sql } from '@app/db'
import type { LedgerOptions } from './load-account.mts'

export async function lockedLedger(options: LedgerOptions = {}) {
  if (!options.query) return
  await options.query(sql`SELECT id FROM ledgers FOR UPDATE`)
}
