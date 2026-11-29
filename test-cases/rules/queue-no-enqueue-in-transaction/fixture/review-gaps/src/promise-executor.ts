import { withTx } from './tx'
import { enqueue } from '@sample/jobs'

export function publish() {
  return withTx(async () => {
    return new Promise((resolve) => {
      enqueue({ id: 'ready' })
      resolve(undefined)
    })
  })
}

export function publishAfterAwait(gate: Promise<void>) {
  return withTx(async () => {
    return new Promise(async (resolve) => {
      await gate
      enqueue({ id: 'delayed' })
      resolve(undefined)
    })
  })
}
