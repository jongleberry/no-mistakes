import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }

const flag = process.env.CI
test.use({ ...(flag ? dynamic : false), baseURL: 'https://example.org/photo/' })
test('local-false-dynamic-before', async ({ page }) => page.goto('tools'))
