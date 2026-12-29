import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...((flag && dynamic) || peer) })
test('local-or-dynamic-after', async ({ page }) => page.goto('tools'))
