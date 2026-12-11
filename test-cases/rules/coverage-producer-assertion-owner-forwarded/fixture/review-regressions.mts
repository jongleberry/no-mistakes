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
