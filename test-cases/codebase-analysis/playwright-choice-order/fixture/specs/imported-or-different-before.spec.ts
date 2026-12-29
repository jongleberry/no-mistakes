import { test } from '@playwright/test'
import { different, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag && different) || peer), baseURL: 'https://example.org/photo/' })
test('imported-or-different-before', async ({ page }) => page.goto('tools'))
