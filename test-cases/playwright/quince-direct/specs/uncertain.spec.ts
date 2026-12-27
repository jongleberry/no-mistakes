import { test } from '@playwright/test'

test('unknown mount', async ({ page }) => {
  const prefix = process.env.QUINCE_PREFIX
  await page.goto(`/${prefix}/fruit/42`)
})
