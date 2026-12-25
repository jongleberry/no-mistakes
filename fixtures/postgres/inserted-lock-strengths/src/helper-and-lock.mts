import type { TxQuery } from '@db/client'

// A lock helper call and a lock at one column of one constant are two locks.
const HELPER_AND_LOCK = `
SELECT
  lock_key(1);
SELECT id FROM rooms
  FOR UPDATE`

export function lockKeyAndRow(query: TxQuery) {
  return query(`${HELPER_AND_LOCK}`)
}
