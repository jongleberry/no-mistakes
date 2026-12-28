import { test } from '@playwright/test'

const cartOptions = { baseURL: 'https://example.org/cart/' }
test.use({ ...cartOptions })
test('spread', async ({ page }) => page.goto('tools'))
