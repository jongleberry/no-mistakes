import { test } from '@playwright/test'

test('profile', async ({ page }) => {
  await page.goto('/account/settings/profile')
})
