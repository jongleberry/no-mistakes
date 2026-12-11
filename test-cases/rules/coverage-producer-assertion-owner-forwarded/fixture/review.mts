import { equal } from 'node:assert/strict'

function verify() { equal(1, 1) }
function noop() {}

export function leaf(callback: () => void) { callback() }
export function wrapper(callback: () => void) { leaf(callback) }

export function chained() { wrapper(verify) }

function invokeFirst(callback: () => void, _unused: () => void) { callback() }
function invokeSecond(_unused: number, callback: () => void) { callback() }
const boundFirst = invokeFirst.bind(null, noop)
const boundSecond = invokeSecond.bind(null, 1)
const boundTable = { ordinary: [verify] } as const

export function boundUnused(key: keyof typeof boundTable) {
  for (const runner of boundTable[key]) boundFirst(runner)
}

export function boundShifted(key: keyof typeof boundTable) {
  for (const runner of boundTable[key]) boundSecond(runner)
}

function invokeAssertion(callback: (actual: number, expected: number) => void) { callback(1, 1) }
const assertions = { ordinary: [equal], scenario: [verify] } as const

export function directAssertion(key: keyof typeof assertions) {
  for (const runner of assertions[key]) invokeAssertion(runner)
}

function assertLeaf(callback: typeof equal) { callback(1, 1) }
function assertThroughChain(callback: typeof equal) { assertLeaf(callback) }
export function chainedAssertion() { assertThroughChain(equal) }

function recursive(callback: () => void, count: number) {
  if (count > 0) recursive(callback, count - 1)
  else callback()
}
export function recursiveEntry() { recursive(verify, 1) }

function constructorLeaf(callback: () => void) { callback() }
class ConstructorWrapper {
  constructor(callback: () => void) { constructorLeaf(callback) }
}
export function constructed() { new ConstructorWrapper(verify) }

function boundLeaf(callback: () => void) { callback() }
function bindSupplied(callback: () => void) {
  const invoke = boundLeaf.bind(null, callback)
  invoke()
}
export function boundParameterChain() { bindSupplied(verify) }
