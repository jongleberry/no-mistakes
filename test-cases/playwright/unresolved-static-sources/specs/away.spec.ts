import { test } from '@playwright/test'

test('visit away', async ({ page }) => {
  await page.goto('/away')
})
