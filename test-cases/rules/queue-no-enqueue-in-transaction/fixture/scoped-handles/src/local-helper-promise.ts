import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

function queueInExecutor() {
  return new Promise<void>(resolve => {
    void enqueue({ id: 'executor' })
    resolve()
  })
}

function runUnknownExecutor(executor: (resolve: () => void) => void) {
  return new Promise<void>(executor)
}

function runCleanExecutor() {
  return new Promise<void>(resolve => resolve())
}

export async function saveViaExecutor(executor: (resolve: () => void) => void) {
  const tx = await beginTransaction()
  await queueInExecutor()
  await runUnknownExecutor(executor)
  await runCleanExecutor()
  await tx.commit()
  await queueInExecutor()
}
