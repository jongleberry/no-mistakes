import { equal } from 'node:assert/strict'
import { broken } from './broken.mts'
import { assertHelper } from './indirect-assert-helper.mts'

function verify() { equal(1, 1) }
function invoke(callback: () => void) { callback() }
function relay(callback: () => void) { invoke(callback) }

const boundAssert = assertHelper.bind(null, verify)
const table = { mixed: [boundAssert, broken] } as const

export function indirectBrokenTable(key: keyof typeof table) {
  for (const runner of table[key]) relay(runner)
}
