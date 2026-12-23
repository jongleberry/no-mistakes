import type { TxQuery } from '@db/client'
import * as constants from './constants.mts'

export function namespaceTail(query: TxQuery) {
  // A namespace member is reported where it is written: constants.mts line 5.
  return query(`SELECT id FROM rooms ${constants.TAIL}`)
}
