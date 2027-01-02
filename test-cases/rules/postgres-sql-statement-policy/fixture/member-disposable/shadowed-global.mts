import type { Pool } from 'pg'

declare global {
  interface Disposable {
    connect(): unknown
  }
}

export default class AsyncDisposable {
  connect(): unknown {
    return {}
  }
}

export async function shadowedGlobal(globalPool: Pool & Disposable) {
  const globalClient = await globalPool.connect()
  await globalClient.query('TRUNCATE shadowed_global')
}

export async function shadowedDefaultClass(defaultClassPool: Pool & AsyncDisposable) {
  const defaultClassClient = await defaultClassPool.connect()
  await defaultClassClient.query('TRUNCATE shadowed_default_class')
}
