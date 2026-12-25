import type { TxQuery } from '@db/client'

// An optional part with a lock of its own, on the line of the other lock.
const HELD = `
SELECT id FROM held FOR UPDATE`
const EXTRA = `
SELECT id FROM extra FOR UPDATE;`

export function lockWithExtra(query: TxQuery, extra: boolean) {
  return query(`${extra ? EXTRA : ''} ${HELD}`)
}
