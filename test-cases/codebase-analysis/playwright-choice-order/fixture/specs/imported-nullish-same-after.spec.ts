import { test } from '@playwright/test'
import { same, peer } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...((flag ? same : undefined) ?? peer) })
test('imported-nullish-same-after', async ({ page }) => page.goto('tools'))
