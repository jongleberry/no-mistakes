import { test } from '@playwright/test'

test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : {})
test('empty', async ({ page }) => page.goto('tools'))
