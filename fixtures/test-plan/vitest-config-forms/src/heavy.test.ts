import { expect, test } from 'vitest'

test('heavy', async () => {
  expect(await import('./heavy')).toBeDefined()
})
