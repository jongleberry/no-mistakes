import { expect, test } from 'vitest'
import { total } from '../src/cart'

test('total', () => {
  expect(total([5])).toBe(5)
})
