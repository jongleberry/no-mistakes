import { test } from '@playwright/test'

const options = process.env.CART ? { baseURL: 'https://example.org/cart/' } : {}
test.use(options)
test('held', async ({ page }) => page.goto('tools'))
