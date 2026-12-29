import { test } from '@playwright/test'
import { dynamic, peer } from '../options'

const flag = process.env.CI
test.use({ ...((flag ? dynamic : undefined) ?? peer), baseURL: 'https://example.org/photo/' })
test('imported-nullish-dynamic-before', async ({ page }) => page.goto('tools'))
