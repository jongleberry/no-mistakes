import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }

const flag = process.env.CI
test.use({ ...(flag ? different : false), baseURL: 'https://example.org/photo/' })
test('local-false-different-before', async ({ page }) => page.goto('tools'))
