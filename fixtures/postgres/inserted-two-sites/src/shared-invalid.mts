import type { TxQuery } from '@db/client'

const WHERE_ACTIVE = `
WHERE active = true
  AND archived_at IS NULL`

export function sharedInvalid(query: TxQuery, on: boolean) {
  // lock-reason: prevents: double booking
  return query(`SELECT id FROM jobs ${on ? WHERE_ACTIVE : ''} FOR UPDATE`)
}
