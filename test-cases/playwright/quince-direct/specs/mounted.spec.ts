import { test } from '@playwright/test'

test('mounted', async ({ page }) => {
  await page.goto('/market/fruit/42')
})
