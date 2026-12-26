import { test } from '@playwright/test'

test('twice mounted', async ({ page }) => {
  await page.goto('https://example.org/docs/docs/guide')
})

test('mounted catch-all', async ({ page }) => {
  await page.goto('https://example.org/docs/other/guide')
})
