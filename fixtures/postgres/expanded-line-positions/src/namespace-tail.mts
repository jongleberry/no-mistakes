import type { TxQuery } from '@db/client'
import * as constants from './constants.mts'

export function namespaceTail(query: TxQuery) {
  // The hole is on line 6.
  return query(`SELECT id FROM rooms ${constants.TAIL}`)
}
