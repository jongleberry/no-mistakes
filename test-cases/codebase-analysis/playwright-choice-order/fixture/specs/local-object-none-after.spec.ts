import { test } from '@playwright/test'
const none = { video: 'on' }
const quiet = { locale: 'en' }

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? none : quiet) })
test('local-object-none-after', async ({ page }) => page.goto('tools'))
