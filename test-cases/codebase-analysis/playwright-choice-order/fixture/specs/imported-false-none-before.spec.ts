import { test } from '@playwright/test'
import { none } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? none : false), baseURL: 'https://example.org/photo/' })
test('imported-false-none-before', async ({ page }) => page.goto('tools'))
