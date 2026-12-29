import { test } from '@playwright/test'
const dynamic = { baseURL: process.env.SITE }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...((flag ? dynamic : undefined) ?? peer), baseURL: 'https://example.org/photo/' })
test('local-nullish-dynamic-before', async ({ page }) => page.goto('tools'))
