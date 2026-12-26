import { test } from '@playwright/test'

test('visit rewrite-missing', async ({ page }) => {
  await page.goto('/rewrite-missing')
})
