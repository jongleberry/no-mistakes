import { test } from '@playwright/test'
import { dynamic } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? dynamic : false) })
test('imported-false-dynamic-after', async ({ page }) => page.goto('tools'))
