import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }

const flag = process.env.CI
test.use({ ...(flag ? dynamic : undefined), baseURL: 'https://example.org/photo/' })
test('local-undefined-dynamic-before', async ({ page }) => page.goto('tools'))
