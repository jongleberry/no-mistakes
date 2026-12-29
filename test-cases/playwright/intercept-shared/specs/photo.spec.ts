import { test } from '@playwright/test'

test('photo', async ({ page }) => {
  await page.goto('/photo/42')
})
