import { test } from '@playwright/test'
const different = { baseURL: 'https://example.org/cart/' }
const peer = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...((flag ? different : undefined) ?? peer), baseURL: 'https://example.org/photo/' })
test('local-nullish-different-before', async ({ page }) => page.goto('tools'))
