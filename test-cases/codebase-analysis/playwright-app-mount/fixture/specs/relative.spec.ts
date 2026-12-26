import { test } from '@playwright/test'

test('relative mount', async ({ page }) => {
  await page.goto('guide')
})
