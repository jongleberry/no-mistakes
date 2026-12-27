import { test } from '@playwright/test'
import { cartTest } from '../fixtures'
import { options } from '../options'

cartTest.describe('cart', () => {
  cartTest.use(options)
  test('basket', async ({ page }) => page.goto('42'))
})

test('tools', async ({ page }) => page.goto('tools'))
