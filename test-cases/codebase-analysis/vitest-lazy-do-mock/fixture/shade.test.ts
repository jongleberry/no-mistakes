import { expect, test, vi } from 'vitest'

vi.doMock('./paints', async (load) => {
  const original = await load<{ mint: string }>()
  return { blush: original.mint }
})

test('mixes mint into blush', async () => {
  const { blush } = await import('./paints')
  expect(blush).toBe('mint')
})
