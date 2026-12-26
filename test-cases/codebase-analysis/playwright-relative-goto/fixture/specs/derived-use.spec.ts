import { test } from '@playwright/test'
const cartTest = test.extend({ baseURL: 'https://example.org/cart/' })
cartTest.use({ baseURL: 'https://example.org/basket/' })
test('suite base', async ({ page }) => page.goto('42'))
