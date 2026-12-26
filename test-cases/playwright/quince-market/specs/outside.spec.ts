import { test } from '@playwright/test'

test('outside', async ({ page }) => {
  await page.goto('/outside/9')
})
