import { expect, test } from 'vitest'
import { ask } from './assistant'

test('answers', async () => {
  await new Promise((resolve) => setTimeout(resolve, 10))
  expect(await ask()).toBe('ok')
})
