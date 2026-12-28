import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { makeOptions } from '../options'

test.describe('cart', () => {
  cartTest.use(makeOptions())
  test('inside', async ({ page }) => page.goto('tools'))
})
