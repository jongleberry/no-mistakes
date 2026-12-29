import { test } from '@playwright/test'
import { dynamic } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? dynamic : undefined) })
test('imported-undefined-dynamic-alone', async ({ page }) => page.goto('tools'))
