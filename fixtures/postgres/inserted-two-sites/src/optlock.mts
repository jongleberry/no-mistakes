import type { TxQuery } from '@db/client'

// The optional lock is written in the hole, before two locks of one constant.
const BOTH = `
SELECT id FROM r FOR UPDATE;
SELECT id FROM r FOR UPDATE`

export function lockBoth(query: TxQuery, first: boolean) {
  return query(`${first ? 'SELECT id FROM q FOR UPDATE;' : ''} ${BOTH}`)
}
