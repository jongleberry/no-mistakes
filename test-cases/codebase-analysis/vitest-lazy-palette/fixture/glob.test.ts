import { expect, test } from 'vitest'

test('glob', async () => {
  const { blush } = await import('./paints')
  const modules = import.meta.glob('./paints.ts')
  expect(Object.values(await modules['./paints.ts']())).toContain(blush)
})
