import { test } from '@playwright/test'

test('explore', async ({ page }) => {
  await page.goto('/explore')
})
