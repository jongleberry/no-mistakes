import type { TxQuery } from '@db/client'

// The optional part moves the call to another column, and the baseline holds
// both. Nothing is inserted from elsewhere.
export function helperopt(query: TxQuery, on: boolean) {
  // lock-reason: prevents: a; writer: b
  return query(`SELECT ${on ? 'x,' : ''} lock_key(1)`)
}
