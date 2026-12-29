import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }

const flag = process.env.CI
test.use({ ...(flag ? different : undefined) })
test('local-undefined-different-alone', async ({ page }) => page.goto('tools'))
