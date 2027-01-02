import { expect, test } from 'vitest'

test('reassigned', async () => {
  let all = await import('./paints')
  if (process.env.RESET) all = await import('./paints')
  expect(all.blush).toBe('coral')
})
