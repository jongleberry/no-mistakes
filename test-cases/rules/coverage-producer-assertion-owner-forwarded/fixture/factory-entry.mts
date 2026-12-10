import { makeRunner } from './runner-factory.mts'

function noop() {}
function indirect(helper: ReturnType<typeof makeRunner>) { helper(noop) }

export function projectedFactoryWithoutProof() { indirect(makeRunner()) }
export function unknownFactoryHelper(helper: ReturnType<typeof makeRunner>) { indirect(helper) }
