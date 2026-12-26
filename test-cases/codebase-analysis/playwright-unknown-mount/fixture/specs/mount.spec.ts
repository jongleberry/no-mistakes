import { test } from '@playwright/test'

test('unknown mount', async ({ page }) => {
  await page.goto('https://example.org/docs/guide')
})
