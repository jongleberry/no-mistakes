import { test } from '@playwright/test'

test('visit proxy', async ({ page }) => {
  await page.goto('/proxy')
})
