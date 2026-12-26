import { test } from '@playwright/test'

test('go', async ({ page }) => {
  await page.goto('/go')
})
