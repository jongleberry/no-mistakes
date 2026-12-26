import { test } from '@playwright/test'

test('admin console', async ({ page }) => {
  await page.goto('/console')
})
