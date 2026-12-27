import { test } from '@playwright/test'

test('reachable pages', async ({ page }) => {
  await page.goto('/market/old/42')
  await page.goto('/market/lot/pear')
  await page.goto('/market/bags/one/two')
})
