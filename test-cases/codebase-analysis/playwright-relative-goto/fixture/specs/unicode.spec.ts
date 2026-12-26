import { test } from '@playwright/test'

test('absolute with Unicode', async ({ page }) => {
  await page.goto('https://example.org/café')
})
