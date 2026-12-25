import type { TxQuery } from '@db/client'

const KEY = `
-- lock-reason: prevents: a; writer: b
SELECT lock_key(1)`

// The reason is written in the SQL above the helper call.
export function hreason(query: TxQuery) {
  return query(`${KEY}`)
}
