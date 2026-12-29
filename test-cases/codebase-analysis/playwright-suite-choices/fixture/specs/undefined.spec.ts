import { test } from '@playwright/test'

test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : undefined)
test('undefined', async ({ page }) => page.goto('tools'))
