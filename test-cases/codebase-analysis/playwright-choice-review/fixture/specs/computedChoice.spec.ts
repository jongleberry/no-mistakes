import { test } from '@playwright/test'

const key = process.env.KEY
test.use({ ...(process.env.CI ? { baseURL: 'https://example.org/cart/' } : {}), baseURL: 'https://example.org/photo/', [key]: 'value' })
test('computedChoice', async ({ page }) => page.goto('tools'))
