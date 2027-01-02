import type { Pool } from 'pg'
import type { MissingBase } from './missing.mjs'

type Cleanup = AsyncDisposable
interface AppPool extends Pool, AsyncDisposable {}
interface ReversedPool extends Disposable, Pool {}
interface AliasedPool extends Pool, Cleanup {}
interface UnknownParentPool extends Pool, UnknownBase {}
interface MissingParentPool extends Pool, MissingBase {}

export async function multiParent(appPool: AppPool) {
  const appClient = await appPool.connect()
  await appClient.query('TRUNCATE extends_async_disposable')
}

export async function reversedParent(revPool: ReversedPool) {
  const revClient = await revPool.connect()
  await revClient.query('TRUNCATE extends_disposable_first')
}

export async function aliasedParent(aliasPool: AliasedPool) {
  const aliasClient = await aliasPool.connect()
  await aliasClient.query('TRUNCATE extends_aliased_disposable')
}

export async function intersectionDisposable(intDispPool: Pool & Disposable) {
  const intDispClient = await intDispPool.connect()
  await intDispClient.query('TRUNCATE intersection_disposable')
}

export async function intersectionAsyncDisposable(intAsyncPool: Pool & AsyncDisposable) {
  const intAsyncClient = await intAsyncPool.connect()
  await intAsyncClient.query('TRUNCATE intersection_async_disposable')
}

export async function unknownParent(unkPool: UnknownParentPool) {
  const unkClient = await unkPool.connect()
  await unkClient.query('TRUNCATE unknown_parent')
}

export async function missingParent(missPool: MissingParentPool) {
  const missClient = await missPool.connect()
  await missClient.query('TRUNCATE missing_parent')
}

export async function unknownIntersection(unkIntPool: Pool & UnknownBase) {
  const unkIntClient = await unkIntPool.connect()
  await unkIntClient.query('TRUNCATE unknown_intersection')
}

export async function shadowedTypeParam<Disposable>(paramPool: Pool & Disposable) {
  const paramClient = await paramPool.connect()
  await paramClient.query('TRUNCATE shadowed_type_param')
}

export async function bareDisposable(resource: Disposable) {
  const bareClient = await resource.connect()
  await bareClient.query('TRUNCATE bare_disposable')
}
