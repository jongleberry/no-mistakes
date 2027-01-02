import { expect, it, vi } from 'vitest'
import { fetchClient } from '../../src/client.ts'

vi.mock('../../src/client.ts', () => ({ fetchClient: () => 'mocked' }))

it('keeps mocked tests when setup has a global bypass', () => {
  expect(fetchClient()).toBe('mocked')
})
