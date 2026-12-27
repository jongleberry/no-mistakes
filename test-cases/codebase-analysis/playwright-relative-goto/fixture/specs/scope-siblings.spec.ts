import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { options } from '../options'

test.describe('checkout', () => {
  cartTest.use(options)
  test('cart', async ({ page }) => page.goto('42'))
})

test.describe('checkout', () => {
  test('tools', async ({ page }) => page.goto('tools'))
})
