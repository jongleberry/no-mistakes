import { equal } from 'node:assert/strict'

export function verify() { equal(1, 1) }
function noop() {}
function invoke(callback = verify) { callback() }
export function identity(runner: typeof invoke) { return runner }

export const importedRunner = identity(invoke.bind(null, noop))
