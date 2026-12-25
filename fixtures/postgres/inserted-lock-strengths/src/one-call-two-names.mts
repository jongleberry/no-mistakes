import type { TxQuery } from '@db/client'

// One call that is an advisory lock and, in this configuration, a lock helper.
const KEY = `
SELECT pg_advisory_lock(1)`

export function lockOnce(query: TxQuery) {
  return query(`${KEY}`)
}
