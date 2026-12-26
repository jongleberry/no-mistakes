import { test } from '@playwright/test'

test('prefix', async ({ page }) => {
  await page.goto('/marketplace/fruit/42')
})
