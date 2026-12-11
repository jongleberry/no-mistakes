import { equal } from 'node:assert/strict'

function verify() { equal(1, 1) }
function staticLeaf(callback) { callback() }
function instanceLeaf(callback) { callback() }

class StaticOnly {
  static constructor(callback) { staticLeaf(callback) }
}

class StaticFieldOnly {
  static ['constructor'] = callback => { staticLeaf(callback) }
}

class Both {
  constructor(callback) { instanceLeaf(callback) }
  static constructor() {}
}

export function staticOnly() { new StaticOnly(verify) }
export function staticFieldOnly() { new StaticFieldOnly(verify) }
export function realConstructor() { new Both(verify) }
