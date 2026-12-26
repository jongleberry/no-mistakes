import { test } from '@playwright/test'

test('dynamic page wins before fallback', async ({ page }) => {
  await page.goto('/photo/9')
})
