import { test } from '@playwright/test'

const options = [{}]
test.use(process.env.CART ? { baseURL: 'https://example.org/cart/' } : options[0])
test('indexed', async ({ page }) => page.goto('tools'))
