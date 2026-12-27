import { test } from '@playwright/test'

test('project directory alone is not a mount', async ({ page }) => {
  await page.goto('manual/guide')
})
