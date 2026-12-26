import { test } from '@playwright/test'

test('absolute control', async ({ page }) => {
  await page.goto('https://example.org/photo/42')
})

test('relative control', async ({ page }) => {
  await page.goto('./42')
})
