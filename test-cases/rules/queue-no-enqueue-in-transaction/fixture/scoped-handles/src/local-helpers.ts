import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

async function publishReceipt(id: string) {
  await enqueue({ id })
}

async function queueReceipt(id: string) {
  await publishReceipt(id)
}

function receiptLabel(id: string) {
  return id.trim()
}

export async function saveReceipt(id: string) {
  const tx = await beginTransaction()
  const label = receiptLabel(id)
  await queueReceipt(label)
  await tx.commit()
  await queueReceipt(label)
}
