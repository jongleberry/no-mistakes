import { test } from '@playwright/test'
import { same } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? same : undefined), baseURL: 'https://example.org/photo/' })
test('imported-undefined-same-before', async ({ page }) => page.goto('tools'))
