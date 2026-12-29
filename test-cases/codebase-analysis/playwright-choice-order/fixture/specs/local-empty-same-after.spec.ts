import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? same : {}) })
test('local-empty-same-after', async ({ page }) => page.goto('tools'))
