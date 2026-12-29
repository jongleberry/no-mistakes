import { test } from '@playwright/test'

test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : { baseURL: process.env.SITE })
test('unknownBase', async ({ page }) => page.goto('tools'))
