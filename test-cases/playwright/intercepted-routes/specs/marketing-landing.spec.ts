import { test } from '@playwright/test'

test('marketing landing', async ({ page }) => {
  await page.goto('/landing')
})
