import { test } from '@playwright/test'
import { dynamic } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? dynamic : {}) })
test('imported-empty-dynamic-after', async ({ page }) => page.goto('tools'))
