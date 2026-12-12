import { equal } from 'node:assert/strict'
import * as api from './exports.mts'

function invoke(callback) { callback() }

export function selected() {
  invoke(api.failed)
  equal(1, 1)
}

export function shadowed() {
  invoke(api.verify)
  equal(1, 1)
}
