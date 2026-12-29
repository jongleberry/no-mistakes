import { test } from '@playwright/test'
import { dynamic, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag && dynamic) || peer), baseURL: 'https://example.org/photo/' })
test('imported-or-dynamic-before', async ({ page }) => page.goto('tools'))
