import { test } from 'vitest'
const { jest: runner } = require('another-runner')
const jest = runner
jest.mock('other', () => ({}))
function helper(require: (name: string) => any) {
  const vi = require('vitest').vi
  vi.mock('shadowed', () => ({}))
}
await import('other')
await import('shadowed')
test('unrelated mock objects', () => {})
