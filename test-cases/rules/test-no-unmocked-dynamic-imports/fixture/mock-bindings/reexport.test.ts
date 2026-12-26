import { test } from 'vitest'
import { jest, tools } from './framework'

const vi = tools
jest.mock('one', () => ({}))
vi.mock('two', () => ({}))
test('uses both re-exported utilities', async () => {
  await import('one')
  await import('two')
})
