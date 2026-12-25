import type { TxQuery } from '@db/client'
import { TAIL } from './constants.mts'

// TAIL is written in another file. The finding belongs to the hole on line 11.
export function importedTail(
  query: TxQuery,
) {
  // one hole
  return query(
    `SELECT id
     FROM rooms ${TAIL}`,
  )
}
