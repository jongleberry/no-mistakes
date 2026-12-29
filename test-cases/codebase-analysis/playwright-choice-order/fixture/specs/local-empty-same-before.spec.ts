import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...(flag ? same : {}), baseURL: 'https://example.org/photo/' })
test('local-empty-same-before', async ({ page }) => page.goto('tools'))
