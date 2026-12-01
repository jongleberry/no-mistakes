import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

const registry: { handler?: typeof enqueue } = {}

export async function returnPublisher() {
  await using tx = await beginTransaction()
  return enqueue
}

export async function returnPublisherConcise() {
  await using tx = await beginTransaction()
  return [0].map(() => enqueue)
}

function storeFromHelper() {
  registry.handler = enqueue
}

export async function storeInScopedHelper() {
  const tx = await beginTransaction()
  storeFromHelper()
  await tx.commit()
}
