import { expect, test } from 'vitest'

test('loads the heavy module', async () => {
  expect(await import('./heavy')).toBeDefined()
})
