import { test } from '@playwright/test'
const none = { video: 'on' }

const flag = process.env.CI
test.use({ ...(flag ? none : false), baseURL: 'https://example.org/photo/' })
test('local-false-none-before', async ({ page }) => page.goto('tools'))
