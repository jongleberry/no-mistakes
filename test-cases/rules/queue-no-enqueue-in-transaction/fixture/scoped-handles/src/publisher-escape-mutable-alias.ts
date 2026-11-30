import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

function retain(callback: typeof enqueue) {
  return { callback }
}

export async function useAfterCommit() {
  const tx = await beginTransaction()
  let send = enqueue
  await tx.commit()
  await send({ id: 'after-commit' })
}

export async function escapeBeforeCommit() {
  const tx = await beginTransaction()
  let send = enqueue
  retain(send)
  await tx.commit()
}
