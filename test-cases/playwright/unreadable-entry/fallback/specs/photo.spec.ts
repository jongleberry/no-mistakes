import { test } from '@playwright/test'

test('visit photo', async ({ page }) => {
  await page.goto('/photo/42')
})
