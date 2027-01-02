import type { Pool } from 'pg'
import AsyncDisposable from './missing.mjs'

interface Disposable<T = unknown> {
  connect(): T
}

interface GenericShadowPool extends Pool, Disposable {}
interface DefaultImportShadowPool extends Pool, AsyncDisposable {}

export async function shadowedGeneric(genPool: GenericShadowPool) {
  const genClient = await genPool.connect()
  await genClient.query('TRUNCATE shadowed_generic')
}

export async function shadowedDefaultImport(defPool: DefaultImportShadowPool) {
  const defClient = await defPool.connect()
  await defClient.query('TRUNCATE shadowed_default_import')
}
