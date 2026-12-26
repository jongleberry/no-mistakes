import { test } from '@playwright/test'

test('relative', async ({ page }) => {
  await page.goto('./42')
  await page.goto('43?tab=details')
  await page.goto(`../cart`)
})
