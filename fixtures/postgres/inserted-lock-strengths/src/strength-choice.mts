import type { TxQuery } from '@db/client'

const WHERE_FREE = `
WHERE free
  AND archived_at IS NULL`

// One lock, whose strength depends on the reading.
export function lockChosen(query: TxQuery, strong: boolean) {
  return query(`SELECT id FROM rooms ${WHERE_FREE} FOR ${strong ? 'UPDATE' : 'SHARE'}`)
}
