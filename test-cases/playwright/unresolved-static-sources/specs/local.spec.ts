import { test } from '@playwright/test'

test('visit local', async ({ page }) => {
  await page.goto('/local')
})
