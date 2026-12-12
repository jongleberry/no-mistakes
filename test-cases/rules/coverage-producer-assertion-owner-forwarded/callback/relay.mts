import { equal } from 'node:assert/strict'
import { broken } from './broken.mts'
import { check } from './factory.mts'
import * as api from './factory.mts'

function invoke(callback) { callback() }
function relay(callback) { invoke(callback) }
function ignore(callback) { return 1 }
function unusedRelay(callback) { ignore(callback) }

export function relayed() {
  relay(broken)
  equal(1, 1)
}

export function unusedRelayInput() {
  unusedRelay(broken)
  equal(1, 1)
}

export function namedFactory() { invoke(check) }
export function namespaceFactory() { invoke(api.check) }
export function importedFactory() { invoke(api.importedCheck) }

export function separateCaller() {
  relay(check)
  equal(1, 1)
}
export function nonCallable() { invoke(api.count) }
