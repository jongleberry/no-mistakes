import { test } from '@playwright/test'
import { different } from '../options'

const flag = process.env.CI
test.use({ ...(flag && different), baseURL: 'https://example.org/photo/' })
test('imported-and-different-before', async ({ page }) => page.goto('tools'))
