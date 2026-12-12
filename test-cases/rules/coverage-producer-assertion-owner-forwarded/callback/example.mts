import { equal } from 'node:assert/strict'
import { broken } from './broken.mts'

function invoke(callback) { callback() }
function ignore(callback) { return 1 }

export function executed() {
  invoke(broken)
  equal(1, 1)
}

export function unused() {
  ignore(broken)
  equal(1, 1)
}
