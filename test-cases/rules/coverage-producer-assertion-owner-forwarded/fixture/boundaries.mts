import { scenario } from './scenario.mts'
import { runStep } from './runner-support.mts'
import { unowned } from './runner.mts'
import assert from 'node:assert/strict'

const shared = [scenario] as const
const privateTable = { ordinary: shared } as const
export const exposedTable = { ordinary: shared } as const

const mutable = { ordinary: [scenario] }
const conditional = { ordinary: [scenario] } as const

export async function exposedAlias(name: keyof typeof privateTable) {
  for (const runner of privateTable[name]) await runStep(runner.name, runner)
}

export async function mutableTable(name: keyof typeof mutable) {
  for (const runner of mutable[name]) await runStep(runner.name, runner)
}

export async function conditionalDispatch(name: keyof typeof conditional, enabled: boolean) {
  for (const runner of conditional[name]) {
    if (enabled) await runStep(runner.name, runner)
  }
}

export async function unownedArgument() {
  await runStep(unowned.name, unowned)
}

Reflect.set(globalThis, '__noMistakesOpaqueRunner', async () => {})
const externalRunner = Reflect.get(globalThis, '__noMistakesOpaqueRunner') as () => Promise<void>
const opaque = { ordinary: [scenario], external: [externalRunner] } as const

export async function opaqueMember(name: keyof typeof opaque) {
  for (const runner of opaque[name]) await runStep(runner.name, runner)
}

export async function twoCalls() {
  await runStep(unowned.name, unowned)
  await runStep(scenario.name, scenario)
}

const typed = { ordinary: [scenario] } as { ordinary: readonly [typeof scenario] }
const literal = { ordinary: [scenario] } as const
const twoStatements = { ordinary: [scenario] } as const
const effectful = { ordinary: [scenario] } as const

function stepName() { return 'scenario' }

export async function nonConstAssertion(name: keyof typeof typed) {
  for (const runner of typed[name]) await runStep('scenario', runner)
}

export async function literalArgument(name: keyof typeof literal) {
  for (const runner of literal[name]) await runStep('scenario', runner)
}

export async function multiStatementBody(name: keyof typeof twoStatements) {
  for (const runner of twoStatements[name]) {
    await runStep(runner.name, runner)
    await runStep(runner.name, runner)
  }
}

export async function effectfulArgument(name: keyof typeof effectful) {
  for (const runner of effectful[name]) await runStep(stepName(), runner)
}

async function needsCallback(callback?: () => Promise<void>) { await callback!() }
const needsArgument = { ordinary: [needsCallback] } as const

export async function unsuppliedTableMember(name: keyof typeof needsArgument) {
  for (const runner of needsArgument[name]) await runStep(runner.name, runner)
}

export async function explicitMemberCallback() { await needsCallback(scenario) }

async function boundRunner(callback?: () => Promise<void>) { await callback!() }
const bound = boundRunner.bind(null, scenario)
const boundUnowned = boundRunner.bind(null, unowned)
const boundScenario = scenario.bind(null)
const boundAssertion = assert.equal.bind(null, 42, 42)
const unfilled = boundRunner.bind(null)
const suppliedTable = { ordinary: [bound, boundScenario, boundAssertion] } as const
const partlySupplied = { ordinary: [bound, boundRunner, unfilled] } as const
const mixedBindings = { ordinary: [bound, boundUnowned] } as const

export async function boundTableMember(name: keyof typeof suppliedTable) {
  for (const runner of suppliedTable[name]) await runStep(runner.name, runner)
}

export async function boundAndUnsupplied(name: keyof typeof partlySupplied) {
  for (const runner of partlySupplied[name]) await runStep(runner.name, runner)
}

export async function mixedBoundMembers(name: keyof typeof mixedBindings) {
  for (const runner of mixedBindings[name]) await runStep(runner.name, runner)
}

const maybeRunner = (process.env.SKIP ? unowned : undefined) ?? scenario
const partlyResolved = boundRunner.bind(null, maybeRunner)
const unresolvedBindings = { ordinary: [partlyResolved] } as const

export async function partialBoundCallback(name: keyof typeof unresolvedBindings) {
  for (const runner of unresolvedBindings[name]) await runStep(runner.name, runner)
}

export async function partialForwardedCallback() {
  await runStep(maybeRunner.name, maybeRunner)
}

async function runParser(parseInt: (input: string) => Promise<void>) { await parseInt('42') }

export async function shadowedBuiltinCallback() { await runParser(maybeRunner) }

export async function knownShadowedCallback() { await runParser(scenario) }

function* dormantRunner(callback: () => Promise<void>) {
  void callback()
  yield 1
}
function discardIterator(runner: () => Generator<number>) { runner() }
const boundDormant = dormantRunner.bind(null, scenario)
const generators = { ordinary: [boundDormant] } as const
export function dormantTable(name: keyof typeof generators) {
  for (const runner of generators[name]) discardIterator(runner)
}

function unreachableRunner(callback: () => Promise<void>) {
  return
  void callback()
}
function invokeVoid(runner: () => void) { runner() }
const boundUnreachable = unreachableRunner.bind(null, scenario)
const unreachableMembers = { ordinary: [boundUnreachable] } as const
export function unreachableTable(name: keyof typeof unreachableMembers) {
  for (const runner of unreachableMembers[name]) invokeVoid(runner)
}

export async function unreachableEntry() {
  return
  await runStep(scenario.name, scenario)
}

function conditionalInitializer(
  callback: () => Promise<void>,
  result: Promise<void> | null = callback(),
) { return result }

const arrowInitializer = (
  callback: () => Promise<void>,
  result: Promise<void> | null = callback(),
) => result

export function explicitInitializerOverride() { conditionalInitializer(scenario, null) }
export function omittedInitializer() { arrowInitializer(scenario) }

function restInitializer(
  callback: () => Promise<void>,
  ...[result = callback()]: [(Promise<void> | null)?]
) { return result }

export function explicitRestInitializerOverride() { restInitializer(scenario, null) }

function computedKey() { return 'method' }
function outerInitializer(callback: () => Promise<void>, result: Promise<void> | null = callback()) {
  void ({ [computedKey()](value = 1) { return value } })
  return result
}
export function explicitComputedInitializerOverride() { outerInitializer(scenario, null) }

function uninvokedComputedMethod(callback: () => Promise<void>) {
  void ({ [computedKey()](value = callback()) { void callback(); return value } })
}
export function uninvokedComputedDefault() { uninvokedComputedMethod(scenario) }

function computedKeyProof() { assert.equal(1, 1); return 'method' }
function createComputedMethod(callback: () => string) { void ({ [callback()]() {} }) }
export function evaluatedComputedKey() { createComputedMethod(computedKeyProof) }

export function readInlineGetter() {
  return ({ get [0]() { assert.equal(1, 1); return 1 } })[0]
}

export function skipInlineGetter() {
  return ({ get [0]() { assert.equal(1, 1); return 1 }, 1: false })[1]
}

export function overwriteInlineGetter() {
  return ({ get [0]() { assert.equal(1, 1); return 1 }, [0]: false })['0']
}

export function readDynamicInlineGetter(key: number) {
  return ({ get [0]() { assert.equal(1, 1); return 1 } })[key]
}

export function overwriteDynamicInlineGetter(key: number) {
  return ({ get [0]() { assert.equal(1, 1); return 1 }, [0]: false })[key]
}

export function inlineGetterWithPrototype(key: string) {
  return ({ get ['__proto__']() { assert.equal(1, 1); return 1 }, __proto__: null })[key]
}

export function overwritePrototypeNamedGetter(key: string) {
  return ({ get ['__proto__']() { assert.equal(1, 1); return 1 }, ['__proto__']: false })[key]
}

export function overwriteGetterWithShorthand(key: string, __proto__: boolean) {
  return ({ get ['__proto__']() { assert.equal(1, 1); return 1 }, __proto__ })[key]
}
