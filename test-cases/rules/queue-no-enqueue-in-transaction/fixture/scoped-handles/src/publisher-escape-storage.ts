import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'
import { formatReceipt } from './local-helper-utils'

type Job = { id: string }
const registry: { handler?: (job: Job) => unknown } = {}

export async function storePublisher() {
  const tx = await beginTransaction()
  registry.handler = enqueue
  registry.handler = formatReceipt
  await tx.commit()
}

export async function storePublisherInSpread() {
  const tx = await beginTransaction()
  const source = { handler: enqueue }
  Object.assign(registry, { ...source })
  await tx.commit()
}

export async function storeBoundPublisher() {
  const tx = await beginTransaction()
  registry.handler = enqueue.bind(undefined)
  await tx.commit()
}

export async function storeCleanObject() {
  const tx = await beginTransaction()
  Object.assign(registry, { handler: formatReceipt })
  await tx.commit()
}
