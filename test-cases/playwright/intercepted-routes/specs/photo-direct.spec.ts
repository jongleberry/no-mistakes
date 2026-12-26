import { test } from '@playwright/test'

test('photo direct', async ({ page }) => {
  await page.goto('/photo/42')
})
