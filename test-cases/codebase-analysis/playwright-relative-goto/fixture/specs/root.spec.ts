import { test } from '@playwright/test'

test('root control', async ({ page }) => {
  await page.goto('/42')
})
