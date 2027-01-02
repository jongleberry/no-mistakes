import { expect, test } from 'vitest'

test('shadow', async () => {
  const { blush } = await import('./paints')
  const read = (blush: string) => blush
  expect(read(blush)).toBe('coral')
})
