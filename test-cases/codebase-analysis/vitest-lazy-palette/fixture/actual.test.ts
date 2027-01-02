import { expect, test, vi } from 'vitest'

test('actual', async () => {
  const { blush } = await import('./paints')
  const all = await vi.importActual('./paints')
  expect(Object.values(all)).toContain(blush)
})
