import { expect, test } from 'vitest'
import { price } from '../../../src/price'

test('price', () => {
  expect(price).toBe(5)
})
