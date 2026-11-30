import { beginTransaction } from '@sample/transactions'
import { enqueue } from '@sample/jobs'

const callbacks: Array<() => unknown> = []
function register(handler: () => unknown) {
  callbacks.push(handler)
}

function publishLater() {
  return enqueue({ id: 'deferred' })
}

export async function passUnfollowedCallback(id: string) {
  const tx = await beginTransaction()
  register(publishLater)
  register(() => id)
  await tx.commit()
}
