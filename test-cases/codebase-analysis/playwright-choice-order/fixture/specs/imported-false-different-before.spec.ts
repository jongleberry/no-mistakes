import { test } from '@playwright/test'
import { different } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? different : false), baseURL: 'https://example.org/photo/' })
test('imported-false-different-before', async ({ page }) => page.goto('tools'))
