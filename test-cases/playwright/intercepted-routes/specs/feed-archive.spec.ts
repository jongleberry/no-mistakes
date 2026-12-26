import { test } from '@playwright/test'

test('feed archive', async ({ page }) => {
  await page.goto('/feed/archive')
})
