import { expect, test } from 'vitest'

test('optional', async () => {
  const all = await import('./paints')
  expect(all?.blush).toBe('coral')
})
