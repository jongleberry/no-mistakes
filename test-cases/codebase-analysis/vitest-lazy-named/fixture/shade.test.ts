import { expect, test, vi } from 'vitest'

async function paint(load: () => Promise<{ mint: string }>) {
  const original = await load()
  return { blush: original.mint }
}

vi.doMock('./paints', paint)

test('mixes mint into blush', async () => {
  const { blush } = await import('./paints')
  expect(blush).toBe('mint')
})
