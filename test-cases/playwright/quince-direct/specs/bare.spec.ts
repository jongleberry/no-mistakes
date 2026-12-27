import { test } from '@playwright/test'

test('bare', async ({ page }) => {
  await page.goto('/fruit/42')
  await page.goto("https://other.example.org/market/fruit/42")
})
