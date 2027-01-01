import { expect, test } from 'vitest'

test('thenable', async () => {
  const { blush } = await import('./thenable')
  expect(blush).toBe('coral')
})
