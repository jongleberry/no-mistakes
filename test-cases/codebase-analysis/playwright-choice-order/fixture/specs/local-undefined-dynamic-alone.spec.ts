import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }

const flag = process.env.CI
test.use({ ...(flag ? dynamic : undefined) })
test('local-undefined-dynamic-alone', async ({ page }) => page.goto('tools'))
