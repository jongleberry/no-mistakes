import { test } from '@playwright/test'

const cartOptions = { baseURL: 'https://example.org/cart/' }
const key = process.env.KEY
test.use({ ...cartOptions, [key]: 'value' })
test('computed', async ({ page }) => page.goto('tools'))
