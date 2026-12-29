import { test } from '@playwright/test'
const none = { video: 'on' }

const flag = process.env.CI
test.use({ ...(flag ? none : undefined) })
test('local-undefined-none-alone', async ({ page }) => page.goto('tools'))
