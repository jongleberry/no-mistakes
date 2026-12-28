import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { pageFactory, makeOptions } from '../support'

cartTest.use(pageFactory())
test.describe('cart', () => {
  cartTest.use(makeOptions())
  test('tools', async ({ page }) => page.goto('tools'))
})
