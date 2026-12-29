import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...((flag ? different : undefined) ?? peer) })
test('local-nullish-different-after', async ({ page }) => page.goto('tools'))
