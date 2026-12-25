import type { TxQuery } from '@db/client'

// `FOR UPDATE` follows inserted lines in one reading and not in the other.
const WHERE_ACTIVE = `
WHERE active = true
  AND archived_at IS NULL`

export function sharedReading(query: TxQuery, on: boolean) {
  return query(`SELECT id FROM jobs ${on ? WHERE_ACTIVE : ''} FOR UPDATE`)
}
