import { test } from '@playwright/test'
import { same } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? same : false) })
test('imported-false-same-after', async ({ page }) => page.goto('tools'))
