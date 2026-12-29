import { test } from '@playwright/test'
import { different } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? different : undefined), baseURL: 'https://example.org/photo/' })
test('imported-undefined-different-before', async ({ page }) => page.goto('tools'))
