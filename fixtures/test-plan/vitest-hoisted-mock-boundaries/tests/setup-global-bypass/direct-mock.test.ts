import { expect, it, vi } from 'vitest'
import { fetchItem } from '../../src/client.ts'

vi.mock('../../src/client.ts', () => ({ fetchItem: async () => 'mocked' }))

it('keeps mocked tests when setup has a global bypass', async () => {
  expect(await fetchItem('1')).toBe('mocked')
})
