import { test } from '@playwright/test'
import { different, peer } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...((flag ? different : undefined) ?? peer) })
test('imported-nullish-different-after', async ({ page }) => page.goto('tools'))
