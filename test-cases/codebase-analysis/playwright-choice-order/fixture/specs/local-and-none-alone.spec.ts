import { test } from '@playwright/test'
const none = { video: 'on' }

const flag = process.env.CI
test.use({ ...(flag && none) })
test('local-and-none-alone', async ({ page }) => page.goto('tools'))
