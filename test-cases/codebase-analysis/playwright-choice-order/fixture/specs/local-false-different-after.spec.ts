import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? different : false) })
test('local-false-different-after', async ({ page }) => page.goto('tools'))
