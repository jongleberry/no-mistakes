import { test } from '@playwright/test'
import { cartTest as checkout } from '../fixtures'
import { options } from '../options'

checkout.describe.serial('cart', () => {
  checkout.use(options)
  test('basket', async ({ page }) => page.goto('42'))
})

test('tools', async ({ page }) => page.goto('tools'))
