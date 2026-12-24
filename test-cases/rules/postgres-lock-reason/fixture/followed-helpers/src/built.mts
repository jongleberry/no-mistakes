// The unread SQL in the helper has its own advisory, so the call needs none.
import { beginTransaction, transaction } from '@app/db'
import { buildInside } from './unread.mts'
import { updateCursor } from './cursor.mts'

export async function built(input: string) {
  await using query = await beginTransaction()
  await buildInside(input, query)
  await query.commit()
}

export async function nested(id: string) {
  await using query = await beginTransaction()
  await transaction(query, async (inner) => {
    await inner('UPDATE jobs SET nested = true WHERE id = $1', [id])
  })
  await query.commit()
}

// The helper may change the isolation level, so it stays unknown after the call.
export async function uxAfterHelper(id: string) {
  await using query = await beginTransaction()
  await updateCursor(id, query)
  // lock-reason: prevents: duplicate run; writer: retry; category: ux
  await query('SELECT id FROM jobs WHERE id = $1 FOR UPDATE', [id])
  await query.commit()
}
