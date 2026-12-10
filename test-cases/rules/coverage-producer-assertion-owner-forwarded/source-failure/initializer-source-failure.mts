import { equal } from 'node:assert/strict'
import { broken } from './initializer-broken-source.mts'

export function assertedInitializer(value = broken()) {
  equal(1, 1)
  return value
}
