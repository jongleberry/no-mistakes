import { expect, test } from 'vitest'

test('conditional', async () => {
  const all = process.env.GREEN ? await import('./paints') : { blush: 'coral' }
  expect(all.blush).toBe('coral')
})
