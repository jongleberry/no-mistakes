import { equal } from 'node:assert/strict'
import { broken } from './initializer-broken-source.mts'

export function assertedInitializer(value = broken()) {
  equal(1, 1)
  return value
}

export function supplied() { assertedInitializer(1) }
export function omitted() { assertedInitializer() }
export function explicitUndefined() { assertedInitializer(undefined) }
export function unknown(value: number | undefined) { assertedInitializer(value) }

function outer(value = assertedInitializer(1)) { return value }
function bypassed(value = assertedInitializer()) { return value }
export function nestedOverride() { outer() }
export function skippedOuter() { equal(1, 1); bypassed(1) }
