import { test } from '@playwright/test'
const none = { video: 'on' }
const quiet = { locale: 'en' }

const flag = process.env.CI
test.use({ ...(flag ? none : quiet), baseURL: 'https://example.org/photo/' })
test('local-object-none-before', async ({ page }) => page.goto('tools'))
