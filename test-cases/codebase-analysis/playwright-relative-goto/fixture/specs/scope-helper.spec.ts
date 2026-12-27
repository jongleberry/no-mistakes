import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { options } from '../options'
import { openTools } from '../navigation'

cartTest.describe.parallel('cart', () => {
  cartTest.use(options)
  test('basket', async ({ page }) => page.goto('42'))
})

test('tools', async ({ page }) => {
  await openTools(page)
})
