import { test } from '@playwright/test'

test('twice mounted', async ({ page }) => {
  await page.goto('https://example.org/docs/docs/guide')
})

test('different segment', async ({ page }) => {
  await page.goto('https://example.org/docs2/guide')
})
