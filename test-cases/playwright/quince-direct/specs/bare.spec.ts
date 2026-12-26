import { test } from '@playwright/test'

test('bare', async ({ page }) => {
  await page.goto('/fruit/42')
})
