import { test } from '@playwright/test'

test('unknown tail', async ({ page }) => {
  const path = process.env.QUINCE_TAIL
  await page.goto(`/market${path}`)
})
