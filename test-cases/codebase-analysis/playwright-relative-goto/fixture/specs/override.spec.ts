import { test } from '@playwright/test'

test.use({ baseURL: 'https://example.org/cart/' })

test('overridden', async ({ page }) => {
  await page.goto('42')
})
