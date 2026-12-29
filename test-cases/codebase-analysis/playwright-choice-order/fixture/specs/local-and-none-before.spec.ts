import { test } from '@playwright/test'
const none = { video: 'on' }

const flag = process.env.CI
test.use({ ...(flag && none), baseURL: 'https://example.org/photo/' })
test('local-and-none-before', async ({ page }) => page.goto('tools'))
