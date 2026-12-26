import { test } from '@playwright/test'

test('possible downstream visit', async ({ page }) => {
  const section = process.env.QUINCE_SECTION
  await page.goto(`/old/${section}/42`)
})
