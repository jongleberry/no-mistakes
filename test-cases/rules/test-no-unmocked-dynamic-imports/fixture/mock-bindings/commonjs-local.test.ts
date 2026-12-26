import { test } from 'vitest'
const { expect: runner } = require('@jest/globals')
const jest = runner
jest.mock('other', () => ({}))
function helper(require: (name: string) => any) {
  const vi = require('vitest').vi
  vi.mock('shadowed', () => ({}))
}
await import('other')
await import('shadowed')
test('unrelated mock objects', () => {})
