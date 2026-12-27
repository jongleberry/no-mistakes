import { test } from '@playwright/test'

test('possible lot', async ({ page }) => {
  const id = process.env.QUINCE_LOT
  await page.goto(`/market/lot/${id}`)
})
