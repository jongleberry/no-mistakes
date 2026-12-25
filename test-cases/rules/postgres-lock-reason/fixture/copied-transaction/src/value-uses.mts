// Form 3: transaction used only as a value.
import assert from 'http-assert'
import { beginTransaction, type TransactionQuery } from '@app/db'
import { makeError, unknownHelper } from '@app/opaque'
import { accountsByTransaction, fakeStore, mutatedStore } from './state.mts'

class LeaseExpired extends Error {
  constructor(public readonly tx: TransactionQuery) {
    super('lease expired')
  }
}

export async function packageAssertUse() {
  await using query = await beginTransaction()
  assert(query, 500, 'needs a transaction')
  await query.query('SELECT 1')
}

export async function thrownErrorUse(ok: boolean) {
  await using query = await beginTransaction()
  if (!ok) {
    throw new LeaseExpired(query)
  }
  await query.query('SELECT 1')
}

export async function localCollectionsUse() {
  await using query = await beginTransaction()
  const localMap = new Map<TransactionQuery, string>()
  const localWeakMap = new WeakMap<TransactionQuery, string>()
  const localSet = new Set<TransactionQuery>()
  const localWeakSet = new WeakSet<TransactionQuery>()
  localMap.set(query, 'acct')
  localMap.get(query)
  localMap.has(query)
  localMap.delete(query)
  localWeakMap.set(query, 'acct')
  localWeakMap.get(query)
  localWeakMap.has(query)
  localWeakMap.delete(query)
  localSet.has(query)
  localSet.delete(query)
  localWeakSet.has(query)
  localWeakSet.delete(query)
  await query.query('SELECT 1')
}

export async function typedAndImportedCollectionUse(
  map: Map<TransactionQuery, string>,
) {
  await using query = await beginTransaction()
  map.get(query)
  accountsByTransaction.get(query)
  accountsByTransaction.has(query)
  accountsByTransaction.set(query, 'acct')
  accountsByTransaction.delete(query)
  await query.query('SELECT 1')
}

// Twins that must be reported.
function localAssert(tx: TransactionQuery) {
  return tx('SELECT id FROM items FOR UPDATE')
}

export async function localAssertTwin() {
  await using query = await beginTransaction()
  await localAssert(query)
}

export async function unthrownErrorTwin() {
  await using query = await beginTransaction()
  const err = new LeaseExpired(query)
  return err
}

export async function thrownFactoryTwin() {
  await using query = await beginTransaction()
  throw makeError(query)
}

export async function mapValueEscapeTwin() {
  await using query = await beginTransaction()
  const localMap = new Map<string, TransactionQuery>()
  localMap.set('key', query)
}

export async function fakeStoreGetTwin() {
  await using query = await beginTransaction()
  fakeStore.get(query)
}

export async function unknownHelperTwin() {
  await using query = await beginTransaction()
  await unknownHelper(query)
}

export async function mutatedStoreGetTwin() {
  await using query = await beginTransaction()
  mutatedStore.get(query)
}

export async function hoistedAssertTwin() {
  await using query = await beginTransaction()
  assert(query)
  function assert(tx: TransactionQuery) {
    return tx('SELECT id FROM items FOR UPDATE')
  }
}

export async function varAssertTwin(flag: boolean) {
  await using query = await beginTransaction()
  if (flag) {
    var assert = unknownHelper
  }
  assert(query)
}
