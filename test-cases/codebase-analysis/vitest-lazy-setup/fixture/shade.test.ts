import { expect, test } from 'vitest'

test('mixes mint into blush', async () => {
  const { blush } = await import('./paints')
  expect(blush).toBe('mint')
})
