import { configuredAssertion, configuredGenerator, exportedVerifyGenerator, identityRepeated, importedRunner, verify } from './factory-bound-support.mts'
import * as helpers from './factory-bound-support.mts'
import { getRunner } from './factory-bound-bridge/get-runner.mts'

function noop() {}
function invoke(callback: () => void) { callback() }
function identity(runner: typeof invoke) { return runner }

export function localFactory() { identity(invoke.bind(null, noop))(verify) }
export function importedFactory() { importedRunner() }
export function namespaceCallback() { helpers.invoke(verify) }

const invokeAlias = helpers.invoke
const runners = { unowned: [noop] } as const
export function namespaceTable(key: keyof typeof runners) {
  for (const runner of runners[key]) invokeAlias(runner)
  verify()
}

export function configuredCallback() { invoke(configuredAssertion) }
export function configuredGeneratorCallback() { invoke(configuredGenerator) }
export function importedGeneratorIdentity() {
  const runner = identityRepeated(exportedVerifyGenerator)
  invoke(runner)
}
export function wrappedFactory() { getRunner()() }
