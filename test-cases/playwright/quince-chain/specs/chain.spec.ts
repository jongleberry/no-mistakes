import { test } from '@playwright/test'

test('redirect chain', async ({ page }) => {
  await page.goto('/old/42')
})
