import { test } from '@playwright/test'

test('prefixed', async ({ page }) => {
  await page.goto('/market/remote')
})
