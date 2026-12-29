import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...((flag ? dynamic : undefined) ?? peer) })
test('local-nullish-dynamic-alone', async ({ page }) => page.goto('tools'))
