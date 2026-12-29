import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }

const flag = process.env.CI
test.use({ ...(flag ? dynamic : {}) })
test('local-empty-dynamic-alone', async ({ page }) => page.goto('tools'))
