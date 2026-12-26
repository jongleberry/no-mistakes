import { test } from '@playwright/test'

test('feed extra', async ({ page }) => {
  await page.goto('/feed-extra')
})
