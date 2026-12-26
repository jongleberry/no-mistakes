import { test, vi as jest } from 'vitest'
import { jest as vi } from '@jest/globals'
jest.doMock('two', () => ({}))
vi.doMock('one', () => ({}))
test('renames both runners', async () => {
  await import('two')
  await import('one')
})
