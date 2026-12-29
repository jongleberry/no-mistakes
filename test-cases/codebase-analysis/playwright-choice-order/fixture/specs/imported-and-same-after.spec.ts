import { test } from '@playwright/test'
import { same } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag && same) })
test('imported-and-same-after', async ({ page }) => page.goto('tools'))
