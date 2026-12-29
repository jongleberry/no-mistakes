import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...(flag ? same : false), baseURL: 'https://example.org/photo/' })
test('local-false-same-before', async ({ page }) => page.goto('tools'))
