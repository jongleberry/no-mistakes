import { test } from '@playwright/test'
import { test as cartTest } from '../fixtures'

test.describe.configure({ mode: 'parallel' })

cartTest('cart', async ({ page }) => {
  await page.goto('42')
})
