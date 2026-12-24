import { expect, test } from 'vitest'
import { price } from './price'

test('price', () => {
  expect(price).toBe(5)
})
