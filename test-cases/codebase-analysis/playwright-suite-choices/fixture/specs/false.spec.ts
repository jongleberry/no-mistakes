import { test } from '@playwright/test'

test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : false)
test('false', async ({ page }) => page.goto('tools'))
