import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { options } from '../options'

cartTest.describe.only('cart', () => {
  cartTest.use(options)
  test('basket', async ({ page }) => page.goto('42'))
})

test.only('tools', async ({ page }) => page.goto('tools'))
