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

const container = { api }
export function stored() {
  invoke(container.api.failed)
  equal(1, 1)
}

import * as barrel from './barrel.mts'
export function nested() {
  invoke(barrel.nested.failed)
  equal(1, 1)
}

import { nested as checks } from './barrel.mts'
export function generatorCallback() {
  invoke(checks.deferred)
}

export function objectCallback() {
  invoke(api.checks.verify)
}
