import { test } from '@playwright/test'

test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : null)
test('null', async ({ page }) => page.goto('tools'))
