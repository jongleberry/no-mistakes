import { test } from '@playwright/test'
import { same, peer } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...((flag && same) || peer) })
test('imported-or-same-after', async ({ page }) => page.goto('tools'))
