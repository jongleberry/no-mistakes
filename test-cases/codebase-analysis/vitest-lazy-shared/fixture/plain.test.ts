import { expect, test } from 'vitest'

test('reads the unmodified shade', async () => {
  const { blush } = await import('./paints')
  expect(blush).toBe('coral')
})
