import { strictEqual } from 'node:assert'
import { terminalWrapper } from './indirect-terminal-helper.mts'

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

function defaultRunner(callback = noOwner) { callback() }
const defaultRunners = { only: [defaultRunner] } as const
function invokeOmitted(runner: (cb?: () => void) => void) { runner() }
function wrapOmitted(runner: (cb?: () => void) => void) { invokeOmitted(runner) }
function invokeUndefined(runner: (cb?: () => void) => void) { runner(undefined) }
function wrapUndefined(runner: (cb?: () => void) => void) { invokeUndefined(runner) }
function invokeSupplied(runner: (cb?: () => void) => void) { runner(first) }
function wrapSupplied(runner: (cb?: () => void) => void) { invokeSupplied(runner) }
declare const maybeCallback: (() => void) | undefined
function invokeUnknownArg(runner: (cb?: () => void) => void) { runner(maybeCallback) }
function wrapUnknownArg(runner: (cb?: () => void) => void) { invokeUnknownArg(runner) }

export function indirectDefaultOmitted(key: keyof typeof defaultRunners) {
  for (const runner of defaultRunners[key]) wrapOmitted(runner)
}
export function indirectDefaultUndefined(key: keyof typeof defaultRunners) {
  for (const runner of defaultRunners[key]) wrapUndefined(runner)
}
export function indirectDefaultSupplied(key: keyof typeof defaultRunners) {
  for (const runner of defaultRunners[key]) wrapSupplied(runner)
}
export function indirectDefaultUnknownArg(key: keyof typeof defaultRunners) {
  for (const runner of defaultRunners[key]) wrapUnknownArg(runner)
}

function runTerminalTable(key: keyof typeof mixed) {
  for (const runner of mixed[key]) terminalWrapper(runner)
}
export function tightBudgetTerminalProducer(key: keyof typeof mixed) {
  strictEqual(1, 1)
  runTerminalTable(key)
}
