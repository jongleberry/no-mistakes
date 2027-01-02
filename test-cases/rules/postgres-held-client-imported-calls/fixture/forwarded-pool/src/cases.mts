import { beginTransaction as begin, beginBoundedTransaction as bounded, shared, other } from './db.mts'
import { forwarded, fallback } from './helpers.mts'

function local(pool?: unknown) {
  return bounded(5, pool)
}

function localFallback(pool = other) {
  return bounded(5, pool)
}

function unresolved(pool = choosePool()) {
  return bounded(5, pool)
}

declare function choosePool(): unknown

function options(input: { pool?: unknown }) {
  return bounded(5, input.pool)
}

function nested(pool?: unknown) {
  return forwarded(pool)
}

function coalesced(pool?: unknown) {
  return bounded(5, pool ?? other)
}

function conditional(flag: boolean) {
  return bounded(5, flag ? shared : other)
}

function rest(...args: unknown[]) {
  return bounded(5, args[0])
}

export async function defaults(flag: boolean) {
  await using tx = await begin()
  await local()
  await local(undefined)
  await forwarded()
  await forwarded(undefined)
  await localFallback()
  await localFallback(undefined)
  await fallback()
  await fallback(undefined)
  await unresolved()
  await bounded(5, shared)
  await options({ pool: shared })
  await nested(shared)
  await coalesced(shared)
  await conditional(flag)
  await rest(shared)
}

export async function reverse() {
  await using tx = await bounded(5, shared)
  await begin()
}

export async function concrete() {
  await using tx = await begin(other)
  await localFallback()
  await fallback(undefined)
  await fallback(shared)
}
