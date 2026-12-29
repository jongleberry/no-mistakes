import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? dynamic : {}) })
test('local-empty-dynamic-after', async ({ page }) => page.goto('tools'))
