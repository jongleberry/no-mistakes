import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? same : undefined) })
test('local-undefined-same-after', async ({ page }) => page.goto('tools'))
