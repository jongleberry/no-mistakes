import { test } from '@playwright/test'

if (process.env.CART) {
  test.use({ baseURL: 'https://example.org/cart/' })
}

test('conditional override', async ({ page }) => page.goto('tools'))
