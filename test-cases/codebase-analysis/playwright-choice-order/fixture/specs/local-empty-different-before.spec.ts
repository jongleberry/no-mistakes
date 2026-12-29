import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }

const flag = process.env.CI
test.use({ ...(flag ? different : {}), baseURL: 'https://example.org/photo/' })
test('local-empty-different-before', async ({ page }) => page.goto('tools'))
