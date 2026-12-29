import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }

const flag = process.env.CI
test.use({ ...(flag ? dynamic : false) })
test('local-false-dynamic-alone', async ({ page }) => page.goto('tools'))
