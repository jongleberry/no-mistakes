import { test } from '@playwright/test'

test('fruit', async ({ page }) => {
  await page.goto('/market/old/42')
})
