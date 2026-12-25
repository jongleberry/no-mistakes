import { expect, test } from 'vitest'
import { total } from '../client/src/cart'

test('waits for the total', async () => {
  await new Promise((resolve) => setTimeout(resolve, 10))
  expect(await import('../src/heavy')).toBeDefined()
  expect(total([5])).toBe(5)
})
