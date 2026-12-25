import { expect, test } from '@playwright/test'
import { total } from '../../client/src/cart'

test('total', () => {
  expect(total([5])).toBe(5)
})
