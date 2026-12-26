import { test } from '@playwright/test'

test('visit redirect-has', async ({ page }) => {
  await page.goto('/redirect-has')
})
