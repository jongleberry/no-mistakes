import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }

const flag = process.env.CI
test.use({ ...(flag && different) })
test('local-and-different-alone', async ({ page }) => page.goto('tools'))
