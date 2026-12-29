import { test } from '@playwright/test'
const none = { video: 'on' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? none : false) })
test('local-false-none-after', async ({ page }) => page.goto('tools'))
