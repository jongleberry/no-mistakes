import { test } from '@playwright/test'

test('absolute', async ({ page }) => {
  await page.goto('https://example.org/market/fruit/42')
})
