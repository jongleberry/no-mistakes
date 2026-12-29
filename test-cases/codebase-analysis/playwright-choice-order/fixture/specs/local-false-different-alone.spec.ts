import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }

const flag = process.env.CI
test.use({ ...(flag ? different : false) })
test('local-false-different-alone', async ({ page }) => page.goto('tools'))
