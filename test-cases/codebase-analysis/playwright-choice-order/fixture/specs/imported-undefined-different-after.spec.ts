import { test } from '@playwright/test'
import { different } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? different : undefined) })
test('imported-undefined-different-after', async ({ page }) => page.goto('tools'))
