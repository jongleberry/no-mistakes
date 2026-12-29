import { test } from '@playwright/test'
import { same } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? same : {}), baseURL: 'https://example.org/photo/' })
test('imported-empty-same-before', async ({ page }) => page.goto('tools'))
