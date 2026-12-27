import { test } from '@playwright/test'
const cartTest = test.extend({ baseURL: 'https://example.org/cart/' })
cartTest.use({ locale: 'en' })
test('suite locale', async ({ page }) => page.goto('tools'))
