import { expect, test } from 'vitest'
import { total } from './cart'

test('adds the prices', () => {
  expect(total([1, 2])).toBe(3)
})
