import type { TxQuery } from '@db/client'

// Two equal statements of one constant are reported on one line, as two.
const LOCKS = `
SELECT pg_advisory_lock(1);
SELECT pg_advisory_lock(1)`

export function lockTwice(query: TxQuery) {
  return query(`${LOCKS}`)
}
