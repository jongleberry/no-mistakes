import { test } from '@playwright/test'

test('mounted route', async ({ page }) => {
  await page.goto('https://example.org/docs/guide')
})
