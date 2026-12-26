import { test } from '@playwright/test'

test('marketing campaign direct', async ({ page }) => {
  await page.goto('/campaign/spring')
})
