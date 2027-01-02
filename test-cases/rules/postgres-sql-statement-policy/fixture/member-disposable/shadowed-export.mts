import type { Pool } from 'pg'

export default interface Disposable {
  connect(): unknown
}

export async function shadowedDefaultInterface(defaultIfacePool: Pool & Disposable) {
  const defaultIfaceClient = await defaultIfacePool.connect()
  await defaultIfaceClient.query('TRUNCATE shadowed_default_interface')
}
