import { test } from '@playwright/test'
const none = { video: 'on' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? none : {}) })
test('local-empty-none-after', async ({ page }) => page.goto('tools'))
