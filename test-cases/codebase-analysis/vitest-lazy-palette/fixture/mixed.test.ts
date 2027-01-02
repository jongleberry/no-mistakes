import { expect, test } from 'vitest'

test('mixed', async () => {
  const { blush } = await import('./paints')
  const all = await import('./paints')
  expect(Object.values(all)).toContain(blush)
})
