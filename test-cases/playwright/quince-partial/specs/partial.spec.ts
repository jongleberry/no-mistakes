import { test } from '@playwright/test'

test('possible fruit route', async ({ page }) => {
  const section = process.env.QUINCE_SECTION
  await page.goto(`/shop/${section}/42`)
})
