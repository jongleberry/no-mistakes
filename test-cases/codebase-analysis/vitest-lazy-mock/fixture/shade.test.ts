import { expect, test, vi } from 'vitest'

vi.mock('./paints', async (importOriginal) => {
  const original = await importOriginal<{ mint: string }>()
  return { blush: original.mint }
})

test('mixes mint into blush', async () => {
  const { blush } = await import('./paints')
  expect(blush).toBe('mint')
})
