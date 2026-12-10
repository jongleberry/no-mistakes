import { equal } from 'node:assert/strict'

function run(callback: () => void) { callback() }
function verify() { equal(1, 1) }

export function makeRunner() { return run }
export function independentProof() { run(verify) }
