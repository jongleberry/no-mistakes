import { test } from '@playwright/test'
import { dynamic, peer } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? dynamic : peer) })
test('imported-object-dynamic-after', async ({ page }) => page.goto('tools'))
