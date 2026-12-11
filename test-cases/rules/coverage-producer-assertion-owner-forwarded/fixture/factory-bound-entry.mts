import { importedRunner, verify } from './factory-bound-support.mts'

function noop() {}
function invoke(callback: () => void) { callback() }
function identity(runner: typeof invoke) { return runner }

export function localFactory() { identity(invoke.bind(null, noop))(verify) }
export function importedFactory() { importedRunner() }
