import { test } from '@playwright/test'
test('studio', async ({ page }) => {
  await page.goto('/studio')
})
