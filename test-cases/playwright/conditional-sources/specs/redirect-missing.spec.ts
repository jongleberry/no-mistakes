import { test } from '@playwright/test'

test('visit redirect-missing', async ({ page }) => {
  await page.goto('/redirect-missing')
})
