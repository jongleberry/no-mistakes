import { equal } from 'node:assert/strict'
import { dormant, makeUnownedRunner } from './runner-factory.mts'

function verify() { equal(1, 1) }
function noop() {}
function invoke(callback: () => unknown) { callback() }
export function discardedGenerator() { invoke(dormant) }
export function executedCallback() { invoke(verify) }

const mixed = { verified: [verify], unowned: [noop] } as const
export function fixedKey() {
  const key = 'verified'
  for (const runner of mixed[key]) invoke(runner)
}
export function laterFixedKey() {
  for (const runner of mixed[laterKey]) invoke(runner)
}
const laterKey = 'verified'
export function computedMethodShadow() {
  const key = 'unowned'
  for (const runner of mixed[key]) invoke(runner)
  return { [Symbol.toPrimitive]() { const key = 'verified'; return key } }
}
export function fixedUnownedKey() {
  for (const runner of mixed['unowned']) invoke(runner)
}
function dispatchMixed(key: keyof typeof mixed) {
  for (const runner of mixed[key]) invoke(runner)
}
export function boundedNestedTable(key: keyof typeof mixed) {
  equal(1, 1)
  dispatchMixed(key)
}

export function boundedOrdinaryCall() {
  equal(1, 1)
  noop()
}
function* dormantTable() { dispatchMixed('unowned') }
function discardTableIterator() { dormantTable() }
export function boundedDormantTable() {
  equal(1, 1)
  discardTableIterator()
}
function skipTable() {
  if (false) dispatchMixed('unowned')
}
export function boundedDeadTable() {
  equal(1, 1)
  skipTable()
}

export function deleteOptionalGetter(key: 'value') {
  delete ({ get value() { verify() } })?.[key]
}
export function deleteGetter(key: 'value') {
  delete ({ get value() { verify() } })[key]
}
export function deleteWithNestedGetter(key: 'value') {
  delete ({ get value() { verify(); return { nested: 0 } } })[key].nested
}
export function deleteWithGetterKey(key: 'value') {
  delete ({ nested: 0 })[({ get value() { verify(); return 'nested' } })[key]]
}
export function numericGetter(key: '1e+21') {
  ({ get [1e21]() { verify() }, '1000000000000000000000': 0 })[key]
}
export function numericRead() {
  ({ get '1e+21'() { verify() } })[1e21]
}

export function negativeKeyDataRead() {
  ({ get value() { verify() }, [-1]: 0 })[-1]
}
export function unaryPlusKeyDataRead() {
  ({ get value() { verify() }, [+1]: 0 })[+1]
}
export function nonLiteralNegativeKeyRead() {
  ({ get value() { verify() }, [-NaN]: 0 })[-NaN]
}
export function wrappedCompoundGetter() {
  (({ get value() { verify(); return 0 }, set value(_next: number) {} })['value'] as number) += 1
}
export function spreadDataOverridesGetter() {
  ({ get value() { verify(); return 0 }, ...{ value: 0 } })['value']
}
export function spreadMethodOverridesGetter() {
  ({ get value() { verify(); return 0 }, ...{ value() { return 0 } } })['value']
}
export function nestedSpreadDataOverridesGetter() {
  ({ get value() { verify(); return 0 }, ...{ ...{ value: 0 } } })['value']
}
export function spreadMissingGetterKey() {
  ({ get value() { verify(); return 0 }, ...{ other: 0 } })['value']
}
const spreadSource = { other: 0 } as unknown
export function spreadOpaqueSource() {
  ({ get value() { verify(); return 0 }, ...spreadSource })['value']
}

const returned = makeUnownedRunner()
const factories = { returned: [returned] } as const
export function factoryTable(key: keyof typeof factories) {
  for (const runner of factories[key]) invoke(runner)
}

class Base {
  constructor(callback: () => void) { callback() }
}
class Middle extends Base {}
class Derived extends Middle {}
export function inheritedCallback() { new Derived(verify) }

function* prepare(callback: () => void, setup: void | null = callback()) {
  invoke(verify)
  yield setup
}
export function omittedGenerator() { prepare(verify) }
export function suppliedGenerator() { prepare(verify, null) }
export function undefinedGenerator() { prepare(verify, undefined) }
export function unknownGenerator(value: void | null) { prepare(verify, value) }

function nested(callback: (n: number) => void, flag: boolean, setup = callback(flag ? 1 : 2)) {
  return setup
}
function conditional(callback: () => void, flag: boolean, setup = flag ? callback() : null) {
  return setup
}
export function nestedArgument(flag: boolean) { nested(verify, flag) }
export function conditionalArm(flag: boolean) { conditional(verify, flag) }

function defaultTableCall(result: void | null = dispatchMixed('unowned')) { return result }
export function defaultTable() { equal(1, 1); defaultTableCall() }
export function boundedDefaultTable() { equal(1, 1); defaultTableCall() }
export function boundedSkippedTable() { equal(1, 1); defaultTableCall(null) }

function runDefault(callback: () => void, setup: void | null = callback()) { return setup }
function makeDefault(_unused?: number, setup: void | null = noop()) { return runDefault }
export function chainedOverride() { makeDefault()(verify, null) }
export function chainedOmission() { makeDefault(1, null)(verify) }

function throughWrapper() { defaultTableCall() }
function throughSkippedWrapper() { defaultTableCall(null) }
export function boundedWrapper() { equal(1, 1); throughWrapper() }
export function boundedSkippedWrapper() { equal(1, 1); throughSkippedWrapper() }

const omittedRunner = runDefault.bind(null, verify)
const undefinedRunner = runDefault.bind(null, verify, undefined)
const skippedRunner = runDefault.bind(null, verify, null)
declare const unknownSetup: void | null
const uncertainRunner = runDefault.bind(null, verify, unknownSetup)
const defaultRunners = {
  omitted: [omittedRunner],
  explicit: [undefinedRunner],
  skipped: [skippedRunner],
  uncertain: [uncertainRunner],
} as const
export function boundOmitted() {
  for (const runner of defaultRunners['omitted']) invoke(runner)
}
export function boundUndefined() {
  for (const runner of defaultRunners['explicit']) invoke(runner)
}
export function boundSkipped() {
  for (const runner of defaultRunners['skipped']) invoke(runner)
}
export function boundUncertain() {
  for (const runner of defaultRunners['uncertain']) invoke(runner)
}

function dualDefault(callback: () => void, proof = callback(), run: void | null = dispatchMixed('unowned')) {
  return [proof, run]
}
const dual = dualDefault.bind(null, verify)
const dualSkipped = dualDefault.bind(null, verify, undefined, null)
const dualTable = { active: [dual], skipped: [dualSkipped] } as const
export function boundNestedTable() {
  for (const runner of dualTable['active']) invoke(runner)
}
export function boundSkippedNestedTable() {
  for (const runner of dualTable['skipped']) invoke(runner)
}

function labeled(callback: () => void, setup = callback(), label: null = null) {
  return [setup, label]
}
const noLabel = labeled.bind(null, verify)
const explicitLabel = labeled.bind(null, verify, undefined, null)
const proofRows = { same: [noLabel, explicitLabel], distinct: [dual, dualSkipped] } as const
export function equivalentDefaults() {
  for (const runner of proofRows['same']) invoke(runner)
}
export function distinctDefaults() {
  for (const runner of proofRows['distinct']) invoke(runner)
}

function sendNull(callback: (setup?: void | null) => unknown) { callback(null) }
function sendUndefined(callback: (setup?: void | null) => unknown) { callback(undefined) }
function sendSpread(callback: (setup?: void | null) => unknown, ...values: [null?]) {
  callback(...values)
}
export function dispatchedNull() {
  for (const runner of defaultRunners['omitted']) sendNull(runner)
}
export function dispatchedUndefined() {
  for (const runner of defaultRunners['omitted']) sendUndefined(runner)
}
export function dispatchedSpread() {
  for (const runner of defaultRunners['omitted']) sendSpread(runner)
}

function sendNumber(callback: (setup?: number) => unknown) { callback(1) }
function numericDefault(setup: number | void = verify()) { return setup }
const numericRunners = { only: [numericDefault] } as const
export function dispatchedNumber() {
  for (const runner of numericRunners['only']) sendNumber(runner)
}

function activateInner(value: void | null = defaultTableCall()) { return value }
function skipInner(value: void | null = defaultTableCall(null)) { return value }
export function selectedChain() { equal(1, 1); activateInner() }
export function skippedInner() { equal(1, 1); skipInner() }
export function skippedChain() { equal(1, 1); activateInner(null) }
function throughChain() { activateInner() }
export function wrappedChain() { equal(1, 1); throughChain() }

function byMode(mode: number, callback: () => void) { callback() }
function chooseMode(flag: boolean) {
  if (flag) return byMode.bind(null, 1)
  return byMode.bind(null, -1)
}
export function boundFactory(flag: boolean) {
  const runner = chooseMode(flag)
  runner(verify)
}
