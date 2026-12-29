import { test } from '@playwright/test'
import { dynamic } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? dynamic : false), baseURL: 'https://example.org/photo/' })
test('imported-false-dynamic-before', async ({ page }) => page.goto('tools'))
