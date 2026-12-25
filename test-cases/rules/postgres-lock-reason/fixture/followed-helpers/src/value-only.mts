// A transaction used only as a value is not a use that can lock. Where the code
// does not prove what receives it, the call keeps its advisory.
import assert, { ok } from 'node:assert'
import httpAssert from 'http-assert'
import { beginTransaction, type TransactionQuery } from '@app/db'
import { check } from '@app/checks'
import { bareLeaf } from './built-leaves.mts'

class Expired extends Error {
  constructor(readonly query: unknown) {
    super('expired')
  }
}

const seen = new WeakMap<object, string>()
const open = new Set<object>()
const taken = new Set<object>()

async function asserted(query: TransactionQuery) {
  assert(query)
  ok(query, 'needs a transaction')
  httpAssert(query, 500)
}
async function looked(query: TransactionQuery) {
  seen.get(query)
  seen.set(query, 'claimed')
  open.has(query)
  open.delete(query)
  const local = new Map<object, number>()
  local.set(query, 1)
}
async function thrown(query: TransactionQuery) {
  if (!query) throw new Expired(query)
  throw new Expired({ query })
}
// The twin: the value uses prove nothing about the helper beside them.
async function thenLocks(query: TransactionQuery) {
  assert(query)
  seen.get(query)
  await bareLeaf({ query })
}

async function unknownCheck(query: TransactionQuery) {
  check(query) // reported
}
async function parameterAssert(assertIt: (value: unknown) => void, query: TransactionQuery) {
  assertIt(query) // reported
}
async function shadowed(query: TransactionQuery, taken: { has(value: unknown): void }) {
  taken.has(query) // reported
}
async function stored(query: TransactionQuery) {
  const held = new Map<string, unknown>()
  held.set('current', query) // reported
}
async function built(query: TransactionQuery) {
  return new Expired(query) // reported
}

export async function quietAssert() {
  await using query = await beginTransaction()
  await asserted(query)
}
export async function quietLookup() {
  await using query = await beginTransaction()
  await looked(query)
}
export async function quietThrow() {
  await using query = await beginTransaction()
  await thrown(query)
}
export async function bare() {
  await using query = await beginTransaction()
  await thenLocks(query)
}
export async function direct() {
  await using query = await beginTransaction()
  assert(query)
  seen.has(query)
}
export async function directUnknown() {
  await using query = await beginTransaction()
  check(query) // reported
}
export async function unknown() {
  await using query = await beginTransaction()
  await unknownCheck(query) // reported
}
export async function parameter() {
  await using query = await beginTransaction()
  await parameterAssert(assert, query) // reported
}
export async function shadow() {
  await using query = await beginTransaction()
  await shadowed(query, taken) // reported
}
export async function kept() {
  await using query = await beginTransaction()
  await stored(query) // reported
}
export async function handedBack() {
  await using query = await beginTransaction()
  await built(query) // reported
}
