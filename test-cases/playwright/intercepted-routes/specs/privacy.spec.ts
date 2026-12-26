import { test } from '@playwright/test'

test('privacy', async ({ page }) => {
  await page.goto('/privacy')
})
