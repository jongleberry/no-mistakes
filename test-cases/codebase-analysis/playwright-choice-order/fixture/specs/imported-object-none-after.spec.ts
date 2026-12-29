import { test } from '@playwright/test'
import { none, quiet } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? none : quiet) })
test('imported-object-none-after', async ({ page }) => page.goto('tools'))
