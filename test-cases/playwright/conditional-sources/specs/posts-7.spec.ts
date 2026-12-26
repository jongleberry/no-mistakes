import { test } from '@playwright/test'

test('visit posts/7', async ({ page }) => {
  await page.goto('/posts/7')
})
