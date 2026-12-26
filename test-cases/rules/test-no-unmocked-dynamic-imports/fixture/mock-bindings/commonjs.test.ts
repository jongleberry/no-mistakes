import { test } from 'vitest'

const { jest: runner } = require('@jest/globals')
const jest = runner
const vi = require('vitest')['vi']
jest.mock('one', () => ({}))
vi.mock(import('two'), () => ({}))

test('loads mocked dependencies', async () => {
  await import('one')
  await import('two')
  await import('setup')
})
