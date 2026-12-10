import { equal } from 'node:assert/strict'

function run(callback: () => void) { callback() }
function verify() { equal(1, 1) }

export function makeRunner() { return run }
export function independentProof() { run(verify) }
export function* dormant() { independentProof() }

function runWithDefault(callback = verify) { callback() }
function noop() {}
export function makeUnownedRunner() { return runWithDefault.bind(null, noop) }

const defaultBound = run.bind(null, noop)
export function makeDefaultBoundRunner(runner = defaultBound) { return runner }
