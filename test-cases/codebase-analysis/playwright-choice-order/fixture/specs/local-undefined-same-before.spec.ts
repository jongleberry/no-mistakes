import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...(flag ? same : undefined), baseURL: 'https://example.org/photo/' })
test('local-undefined-same-before', async ({ page }) => page.goto('tools'))
