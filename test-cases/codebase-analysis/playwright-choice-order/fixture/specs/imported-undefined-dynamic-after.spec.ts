import { test } from '@playwright/test'
import { dynamic } from '../options'

const flag = process.env.CI
test.use({ baseURL: 'https://example.org/photo/', ...(flag ? dynamic : undefined) })
test('imported-undefined-dynamic-after', async ({ page }) => page.goto('tools'))
