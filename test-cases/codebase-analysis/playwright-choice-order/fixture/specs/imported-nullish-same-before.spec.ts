import { test } from '@playwright/test'
import { same, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag ? same : undefined) ?? peer), baseURL: 'https://example.org/photo/' })
test('imported-nullish-same-before', async ({ page }) => page.goto('tools'))
