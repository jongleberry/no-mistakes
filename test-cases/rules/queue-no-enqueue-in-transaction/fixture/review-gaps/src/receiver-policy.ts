import { withTx } from './tx'
import type { QueryFn } from './tx'

export function write(queues: { push(job: string): void }[]) {
  return withTx(async (tx: QueryFn & { jobs: { enqueue(job: string): void } }) => {
    for (const queue of queues) {
      queue.push('ready')
    }
    tx.jobs.enqueue('ready')
    ;['ready'].forEach(tx.jobs.enqueue)
  })
}
