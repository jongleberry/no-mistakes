import { test } from '@playwright/test'

test('non-page targets', async ({ page }) => {
  await page.goto('/market/fruit/pick')
  await page.goto('/market/fruit/list.txt')
})
