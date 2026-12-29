import { test } from '@playwright/test'

test.use({ ...(process.env.CI && { video: 'on' }), baseURL: 'https://example.org/photo/' })
test('reviewGuard', async ({ page }) => page.goto('tools'))
