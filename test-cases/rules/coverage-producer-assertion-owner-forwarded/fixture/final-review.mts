import { equal } from 'node:assert/strict'
import { spawnSync } from 'node:child_process'

function verify() { equal(1, 1) }
function noop() {}

function withDefault(callback = noop) { callback() }
export function omittedDefault() { withDefault() }
export function undefinedDefault() { withDefault(undefined) }
export function explicitDefault() { withDefault(verify) }
export function unknownDefault(callback: () => void) { withDefault(callback) }

function defaultRunner(callback = noop) { callback() }
const defaults = { ordinary: [defaultRunner] } as const
function invoke(callback: () => void) { callback() }
export function defaultTable(key: keyof typeof defaults) {
  for (const runner of defaults[key]) invoke(runner)
}
export function supplyDefaultRunner() { defaultRunner(verify) }

function supplied(callback: () => void) { callback() }
function indirect(helper: typeof supplied) { helper(noop) }
export function projectedWithoutProof() { indirect(supplied) }
export function unknownHelper(helper: typeof supplied) { indirect(helper) }
export function independentProof() { supplied(verify) }

export function modeledDispatch(run: typeof spawnSync) { run('checks') }
export function withContract() { modeledDispatch(spawnSync) }
export function unknownDispatch(run: typeof spawnSync) { modeledDispatch(run) }
export function contractOwner() { equal(1, 1) }

class DirectConstructor {
  constructor(callback: () => void) { callback() }
}
export function knownConstructor() { new DirectConstructor(verify) }
export function unknownConstructor(callback: () => void) { new DirectConstructor(callback) }

export function repeatedCallback() {
  invoke(verify)
  invoke(verify)
}
const bound = supplied.bind(null, verify)
const repeated = { first: [bound], second: [bound] } as const
export function repeatedMember(key: keyof typeof repeated) {
  for (const runner of repeated[key]) invoke(runner)
}


function withDependentDefault(fallback = verify, callback = fallback) { callback() }
export function dependentDefault() { withDependentDefault(noop) }

const mixed = { verified: [verify], unverified: [noop] } as const
export function assertedMixedTable(key: keyof typeof mixed) {
  for (const runner of mixed[key]) invoke(runner)
  equal(1, 1)
}

function runWithProof(runner: (proof: () => void) => void) { runner(verify) }
const suppliedMembers = { ordinary: [supplied] } as const
export function tableMemberWithArgument(key: keyof typeof suppliedMembers) {
  for (const runner of suppliedMembers[key]) runWithProof(runner)
}

class InheritedConstructor extends DirectConstructor {}
export function inheritedConstructor() { new InheritedConstructor(verify) }

function* sleepingDispatch() { invoke(verify) }
export function discardedGeneratorDispatch() { sleepingDispatch() }

function initializerDispatch(value: void | null = invoke(verify)) { return value }
export function skipDispatchInitializer() { initializerDispatch(null) }

export function liveBuiltinDispatch() { [1].forEach(verify) }
export function deadBuiltinDispatch() { if (false) { [1].forEach(verify) } }

export function benignInitializer(value = Number('1')) { return value }
export function builtinCallbackInitializer(value = [1].forEach(verify)) { return value }
