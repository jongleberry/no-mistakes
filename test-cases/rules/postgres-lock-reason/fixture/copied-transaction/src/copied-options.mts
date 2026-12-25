// Form 1: transaction copied into an options object.
import { beginTransaction, type TransactionQuery } from '@app/db'
import { opaqueHelper } from '@app/opaque'
import {
  lockInClient,
  lockInOptions,
  repeatedSpreadHelper,
  spreadOverwriteHelper,
  touch,
  touchClient,
  touchMerged,
  touchRestClientEscape,
  touchRestCopy,
  type TouchOptions,
} from './helpers.mts'

export async function plainObjectCopy() {
  await using query = await beginTransaction()
  const next = { query }
  await touch(next)
}

export async function spreadObjectCopy(options: TouchOptions = {}) {
  await using query = await beginTransaction()
  const next = { ...options, query }
  await touch(next)
  await query.query('SELECT 1')
}

export async function coalesceObjectCopy(id: string, options?: TouchOptions) {
  await using query = await beginTransaction()
  const opts = options ?? {}
  const next = { ...opts, query }
  await touch(next)
  await touchMerged(id, next)
}

export async function withClientCopy() {
  await using query = await beginTransaction()
  const next = { query, client: query.client }
  await touchClient(next)
}

export async function inlineWithClientCopy() {
  await using query = await beginTransaction()
  await touchClient({ query, client: query.client })
}

// Twins that must be reported.
export async function spreadLockUnreasoned(options: TouchOptions = {}) {
  await using query = await beginTransaction()
  const next = { ...options, query }
  await lockInOptions(next)
}

export async function clientLockUnreasoned() {
  await using query = await beginTransaction()
  const next = { query, client: query.client }
  await lockInClient(next)
}

export async function spreadOpaqueEscape(options: TouchOptions = {}) {
  await using query = await beginTransaction()
  const next = { ...options, query }
  await opaqueHelper(next)
}

export async function mutatedObjectEscape(
  options: TouchOptions,
  other: TransactionQuery,
) {
  await using query = await beginTransaction()
  const next = { ...options, query }
  next.query = other
  await touch(next)
}

export async function returnedObjectEscape(options: TouchOptions = {}) {
  await using query = await beginTransaction()
  const next = { ...options, query }
  return next
}

export async function destructuredRestCopyRead(id: string) {
  await using query = await beginTransaction()
  return touchRestCopy(id, { query })
}

export async function destructuredRestClientEscape(id: string) {
  await using query = await beginTransaction()
  return touchRestClientEscape(id, { query, client: query.client })
}

export async function spreadOverwriteTwin(options: TouchOptions = {}) {
  await using query = await beginTransaction()
  await spreadOverwriteHelper(options, query)
}

export async function repeatedSpreadCheck(options: TouchOptions = {}) {
  await using query = await beginTransaction()
  await repeatedSpreadHelper(options, query)
}
