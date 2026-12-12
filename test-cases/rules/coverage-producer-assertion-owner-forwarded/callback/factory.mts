function verify() {}
function makeAssertion(callback) { return callback }
export const check = makeAssertion(verify)

import { create } from './maker.mts'
export const importedCheck = create(verify)
export const count = 42
