import { test } from '@playwright/test'

test('visit', async ({ page }) => {
  await page.goto('/')
})
