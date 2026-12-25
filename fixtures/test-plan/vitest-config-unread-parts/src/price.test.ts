import { expect, test } from 'vitest'
import { price } from './price'

test('price', () => {
  expect(price(250)).toBe(2.5)
})
