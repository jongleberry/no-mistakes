import { test } from '@playwright/test'

test('unproven', async ({ page }) => {
  await page.goto('/market/seed/elm')
})
