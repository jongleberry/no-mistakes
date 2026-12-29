import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...(flag ? same : false) })
test('local-false-same-alone', async ({ page }) => page.goto('tools'))
