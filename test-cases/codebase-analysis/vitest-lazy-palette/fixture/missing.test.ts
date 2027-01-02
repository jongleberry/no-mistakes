import { expect, test } from 'vitest'

test('missing', async () => {
  const { absent } = await import('./paints')
  expect(absent).toBeUndefined()
})
