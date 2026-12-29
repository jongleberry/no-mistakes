import { test } from '@playwright/test'
import { dynamic, peer } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...((flag ? dynamic : undefined) ?? peer) })
test('imported-nullish-dynamic-after', async ({ page }) => page.goto('tools'))
