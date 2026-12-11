import { equal } from 'node:assert/strict'

export function verify() { equal(1, 1) }
function noop() {}
export function invoke(callback = verify) { callback() }
export function identity(runner: typeof invoke) { return runner }
export function identityRepeated<T>(runner: T): T {
  if (runner) return runner
  return runner
}

export const importedRunner = identity(invoke.bind(null, noop))
function assertionFactory(callback: () => void) { return callback }
export const configuredAssertion = assertionFactory(verify)
function* verifyGenerator() { equal(1, 1) }
export function* exportedVerifyGenerator() { equal(1, 1) }
export const configuredGenerator = assertionFactory(verifyGenerator)
