import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...(flag ? different : peer) })
test('local-object-different-alone', async ({ page }) => page.goto('tools'))
