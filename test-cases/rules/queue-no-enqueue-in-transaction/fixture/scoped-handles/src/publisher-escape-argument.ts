import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'
import { formatReceipt } from './local-helper-utils'

type Job = { id: string }

function invoke(handler: (job: Job) => unknown, job: Job) {
  handler(job)
}

function invokeThroughCall(items: Job[], publish: boolean) {
  items.forEach.call(items, publish ? enqueue : formatReceipt)
}

function invokeThroughApply(items: Job[], publish: boolean) {
  items.forEach.apply(items, [publish ? enqueue : formatReceipt])
}

export async function passPublisher(id: string, publish: boolean) {
  const tx = await beginTransaction()
  invoke(enqueue, { id })
  invokeThroughCall([{ id }], publish)
  invokeThroughApply([{ id }], publish)
  await tx.commit()
  invoke(enqueue, { id })
}
