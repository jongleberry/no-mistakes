import { strictEqual } from 'node:assert'

function first() { strictEqual(1, 1) }
function second() { strictEqual(2, 2) }
function noOwner() {}
function leaf(callback: () => void) { callback() }
function wrapper(callback: () => void) { leaf(callback) }
function outerWrapper(callback: () => void) { wrapper(callback) }

const table = { first: [first], second: [second] } as const
const mixed = { first: [first], noOwner: [noOwner] } as const
const boundFirst = leaf.bind(null, first)
const boundTable = { only: [boundFirst] } as const

export function firstCaller() { wrapper(first) }
export function secondCaller() { wrapper(second) }
export function unownedCaller() { wrapper(noOwner) }
export function dynamicTable(key: keyof typeof table) {
  for (const runner of table[key]) wrapper(runner)
}
export function mixedTable(key: keyof typeof mixed) {
  for (const runner of mixed[key]) wrapper(runner)
}
export function externalCallback(callback: () => void) {
  wrapper(callback)
}
export function deepChainFirst() { outerWrapper(first) }
export function deepChainMixedTable(key: keyof typeof mixed) {
  for (const runner of mixed[key]) outerWrapper(runner)
}
export function boundMemberTable(key: keyof typeof boundTable) {
  for (const runner of boundTable[key]) wrapper(runner)
}
export function boundedIndirectTable(key: keyof typeof mixed) {
  strictEqual(1, 1)
  for (const runner of mixed[key]) wrapper(runner)
}
export function boundedIndirectTableDepth(key: keyof typeof mixed) {
  strictEqual(1, 1)
  for (const runner of mixed[key]) wrapper(runner)
}
