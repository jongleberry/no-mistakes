import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...((flag && dynamic) || peer), baseURL: 'https://example.org/photo/' })
test('local-or-dynamic-before', async ({ page }) => page.goto('tools'))
