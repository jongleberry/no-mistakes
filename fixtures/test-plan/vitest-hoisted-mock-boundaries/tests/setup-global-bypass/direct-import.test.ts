import { expect, it } from 'vitest'
import { fetchItem } from '../../src/client.ts'

it('keeps direct importers when setup has a global bypass', async () => {
  expect(await fetchItem('1')).toBe('real:1')
})
