import { test } from '@example/fixtures'

test.use({ baseURL: 'https://example.org/cart/' })

test('package use', async ({ page }) => {
  await page.goto('42')
})
