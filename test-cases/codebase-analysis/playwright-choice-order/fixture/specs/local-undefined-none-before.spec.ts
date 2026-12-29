import { test } from '@playwright/test'
const none = { video: 'on' }

const flag = process.env.CI
test.use({ ...(flag ? none : undefined), baseURL: 'https://example.org/photo/' })
test('local-undefined-none-before', async ({ page }) => page.goto('tools'))
