import { test } from '@playwright/test'

test('gallery grid', async ({ page }) => {
  await page.goto('/gallery/grid')
})
