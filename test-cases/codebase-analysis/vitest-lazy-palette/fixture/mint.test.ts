import { expect, test } from 'vitest'

test('cool', async () => {
  const { mint } = await import('./paints')
  expect(mint).toBe('mint')
})
