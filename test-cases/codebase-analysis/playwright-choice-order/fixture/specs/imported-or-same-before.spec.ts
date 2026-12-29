import { test } from '@playwright/test'
import { same, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag && same) || peer), baseURL: 'https://example.org/photo/' })
test('imported-or-same-before', async ({ page }) => page.goto('tools'))
