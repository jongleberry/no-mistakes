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

export function publishFromNamedExecutor(gate: Promise<void>) {
  return withTx(async () => {
    const executor = async (resolve: (value: void) => void) => {
      await gate
      enqueue({ id: 'named' })
      resolve(undefined)
    }
    const alias = executor
    return new Promise(alias)
  })
}
