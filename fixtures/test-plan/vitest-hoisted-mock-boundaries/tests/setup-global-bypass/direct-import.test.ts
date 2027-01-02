import { expect, it } from 'vitest'
import { fetchClient } from '../../src/client.ts'

it('keeps direct importers when setup has a global bypass', () => {
  expect(fetchClient()).toBe('real')
})
