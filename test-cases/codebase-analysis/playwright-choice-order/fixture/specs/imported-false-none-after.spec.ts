import { test } from '@playwright/test'
import { none } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? none : false) })
test('imported-false-none-after', async ({ page }) => page.goto('tools'))
