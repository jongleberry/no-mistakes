import { test } from '@playwright/test'
const same = { baseURL: 'https://example.org/photo/' }

const flag = process.env.CI
test.use({ ...(flag && same) })
test('local-and-same-alone', async ({ page }) => page.goto('tools'))
