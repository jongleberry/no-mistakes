import type { Pool } from 'pg'

interface Disposable {
  connect(): unknown
}

type AsyncDisposable = UnknownBase

interface ShadowedPool extends Pool, Disposable {}

export async function shadowedInterface(ifacePool: ShadowedPool) {
  const ifaceClient = await ifacePool.connect()
  await ifaceClient.query('TRUNCATE shadowed_interface')
}

export async function shadowedIntersection(shIntPool: Pool & Disposable) {
  const shIntClient = await shIntPool.connect()
  await shIntClient.query('TRUNCATE shadowed_intersection')
}

export async function shadowedAlias(shAliasPool: Pool & AsyncDisposable) {
  const shAliasClient = await shAliasPool.connect()
  await shAliasClient.query('TRUNCATE shadowed_alias')
}
