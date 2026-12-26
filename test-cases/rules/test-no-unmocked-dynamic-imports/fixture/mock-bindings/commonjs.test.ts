import { test } from 'vitest'

const { jest } = require('@jest/globals')
const vi = require('vitest')['vi']
jest.mock('one', () => ({}))
vi.mock(import('two'), () => ({}))

test('loads mocked dependencies', async () => {
  await import('one')
  await import('two')
  await import('setup')
})
