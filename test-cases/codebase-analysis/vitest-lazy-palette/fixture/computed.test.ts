import { expect, test, vi as fake } from 'vitest'

test('computed', async () => {
  const { blush } = await import('./paints')
  const path = process.env.PALETTE ?? './paints'
  const all = await fake.importActual(path)
  expect(Object.values(all)).toContain(blush)
})
