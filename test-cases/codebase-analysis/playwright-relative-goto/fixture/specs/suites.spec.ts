import { test } from '@playwright/test'

test.describe('custom base', () => {
  test.use({ baseURL: 'https://example.org/cart/' })
  test('opaque route', async ({ page }) => {
    await page.goto('42')
  })
})

test.describe('native sibling', () => {
  test('native base', async ({ page }) => {
    await page.goto('tools')
  })
})
