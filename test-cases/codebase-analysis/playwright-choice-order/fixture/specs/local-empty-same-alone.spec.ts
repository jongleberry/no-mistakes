import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...(flag ? same : {}) })
test('local-empty-same-alone', async ({ page }) => page.goto('tools'))
