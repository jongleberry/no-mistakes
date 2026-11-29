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

export function useMapperAndExecutor(gate: Promise<void>) {
  return withTx(async () => {
    const callback = async () => {
      await gate
      enqueue({ id: 'dual-use' })
    }
    Array.from([0], callback)
    return new Promise(callback)
  })
}

export function useSettlerAndOrdinaryParameter() {
  return withTx(async () => {
    const callback = (invoke: () => void) => invoke()
    Array.from([() => enqueue({ id: 'via-mapper' })], callback)
    return new Promise(callback)
  })
}

export function shareCallbackAcrossTransactions(gate: Promise<void>) {
  const shared = () => enqueue({ id: 'shared' })
  withTx(async () => [0].map(shared))
  return withTx(async () => {
    return new Promise(async (resolve) => {
      await gate
      ;[0].map(shared)
      resolve(undefined)
    })
  })
}

export function passSettlersToThen() {
  return withTx(() => new Promise<void>((resolve, reject) => {
    const other = Promise.resolve()
    other.then(resolve, reject)
  }))
}

export function passSettlerToForEach() {
  return withTx(() => new Promise<number>((resolve) => {
    ;[1].forEach(resolve)
  }))
}
