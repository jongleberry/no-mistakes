import { test } from '@playwright/test'

test('static page precedes conditional rewrite', async ({ page }) => {
  await page.goto('/feed')
})
