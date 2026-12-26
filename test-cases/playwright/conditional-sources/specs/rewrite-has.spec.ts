import { test } from '@playwright/test'

test('visit rewrite-has', async ({ page }) => {
  await page.goto('/rewrite-has')
})
