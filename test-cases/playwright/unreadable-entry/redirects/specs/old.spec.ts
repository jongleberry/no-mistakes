import { test } from '@playwright/test'

test('visit old', async ({ page }) => {
  await page.goto('/old/42')
})
