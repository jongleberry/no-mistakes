import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { options } from '../options'

test.describe(() => {
  cartTest.use(options)
  test('cart', async ({ page }) => page.goto('42'))
})

test('tools', async ({ page }) => page.goto('tools'))
