import { test } from '@playwright/test'

test('read', async ({ page }) => {
  await page.goto('/elsewhere')
})
