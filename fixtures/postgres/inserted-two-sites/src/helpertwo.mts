import type { TxQuery } from '@db/client'

const KEYS = `
SELECT lock_key(1);
SELECT lock_key(2)`

// Two lock helper calls with no reason: two findings.
export function helpertwo(query: TxQuery) {
  return query(`${KEYS}`)
}
