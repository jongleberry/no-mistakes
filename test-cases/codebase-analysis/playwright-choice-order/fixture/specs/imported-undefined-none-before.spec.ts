import { test } from '@playwright/test'
import { none } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? none : undefined), baseURL: 'https://example.org/photo/' })
test('imported-undefined-none-before', async ({ page }) => page.goto('tools'))
