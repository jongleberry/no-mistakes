import { test } from '@playwright/test'
import { different, peer } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? different : peer) })
test('imported-object-different-after', async ({ page }) => page.goto('tools'))
