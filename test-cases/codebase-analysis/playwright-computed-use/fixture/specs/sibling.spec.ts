import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { makeOptions } from '../options'

test.describe('cart', () => {
  const options = makeOptions()
  cartTest.use(options)
  test('inside', async ({ page }) => page.goto('tools'))
})
test.describe('cart', () => {
  test('sibling', async ({ page }) => page.goto('tools'))
})
