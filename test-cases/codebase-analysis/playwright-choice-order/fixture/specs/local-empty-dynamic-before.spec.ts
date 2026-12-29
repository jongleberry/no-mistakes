import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }

const flag = process.env.CI
test.use({ ...(flag ? dynamic : {}), baseURL: 'https://example.org/photo/' })
test('local-empty-dynamic-before', async ({ page }) => page.goto('tools'))
