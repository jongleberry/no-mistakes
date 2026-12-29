import { test } from '@playwright/test'

test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : { baseURL: 'https://example.org/photo/' })
test('local', async ({ page }) => page.goto('tools'))
