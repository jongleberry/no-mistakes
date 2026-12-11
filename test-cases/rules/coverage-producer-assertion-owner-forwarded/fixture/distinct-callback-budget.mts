import { deepEqual, equal, ok } from 'node:assert/strict'

function assertionHelper() { ok(1, 1) }
function invokeThenAssert(callback: () => void) {
  callback()
  assertionHelper()
}

export function distinctCallbackBindings() {
  invokeThenAssert(equal)
  invokeThenAssert(deepEqual)
}
