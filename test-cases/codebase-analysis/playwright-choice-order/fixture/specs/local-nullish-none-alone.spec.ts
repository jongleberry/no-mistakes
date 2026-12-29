import { test } from '@playwright/test'
const none = { video: 'on' }
const quiet = { locale: 'en' }

const flag = process.env.CI
test.use({ ...((flag ? none : undefined) ?? quiet) })
test('local-nullish-none-alone', async ({ page }) => page.goto('tools'))
