import { test } from '@playwright/test'
import { none } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? none : {}), baseURL: 'https://example.org/photo/' })
test('imported-empty-none-before', async ({ page }) => page.goto('tools'))
