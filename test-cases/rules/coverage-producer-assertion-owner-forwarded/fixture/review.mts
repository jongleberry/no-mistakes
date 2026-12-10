import { equal } from 'node:assert/strict'

function verify() { equal(1, 1) }
function noop() {}

function leaf(callback: () => void) { callback() }
function wrapper(callback: () => void) { leaf(callback) }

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
