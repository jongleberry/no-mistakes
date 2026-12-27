import { test } from '@playwright/test'

test('possible stall', async ({ page }) => {
  const slug = process.env.QUINCE_SLUG
  await page.goto(`/market/${slug}`)
})
