import { test } from '@playwright/test'

test('remote', async ({ page }) => {
  await page.goto('/remote')
})
