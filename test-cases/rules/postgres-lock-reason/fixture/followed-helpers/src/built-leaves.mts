// What the helpers of `built-once.mts` end in.
import { type TransactionQuery } from '@app/db'

export async function writeLeaf({ query }: { query: TransactionQuery }) {
  await query('UPDATE jobs SET seen = true')
}

// The rule reads this lock where it is written and reports it there.
export async function bareLeaf({ query }: { query: TransactionQuery }) {
  await query('SELECT id FROM jobs FOR UPDATE') // reported at the lock
}

// No check reads this lock, so the call that leads here keeps its advisory.
export async function unreadLeaf(options: { query?: TransactionQuery }) {
  const run = options.query!
  await run('SELECT id FROM slots FOR UPDATE')
}
