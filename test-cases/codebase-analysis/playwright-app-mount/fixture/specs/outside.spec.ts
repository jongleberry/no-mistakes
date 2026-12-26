import { test } from '@playwright/test'

test('outside the configured mount', async ({ page }) => {
  await page.goto('/guide')
  await page.goto('https://example.org/docs2/guide')
})
