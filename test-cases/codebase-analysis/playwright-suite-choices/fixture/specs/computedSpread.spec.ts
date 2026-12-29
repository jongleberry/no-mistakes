import { test } from '@playwright/test'

const key = process.env.KEY
test.use({ ...{ [key]: 'value' }, baseURL: 'https://example.org/cart/' })
test('computedSpread', async ({ page }) => page.goto('tools'))
