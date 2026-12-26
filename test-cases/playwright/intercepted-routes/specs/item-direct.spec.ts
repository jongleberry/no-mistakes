import { test } from '@playwright/test'

test('item direct', async ({ page }) => {
  await page.goto('/feed/item/7')
})
