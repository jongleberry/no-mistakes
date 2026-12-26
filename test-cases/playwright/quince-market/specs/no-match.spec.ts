import { test } from '@playwright/test'

test('no-match', async ({ page }) => {
  await page.goto('/market/lot/elm')
})
