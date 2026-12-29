import { test } from '@playwright/test'
import { dynamic } from '../options'

const flag = process.env.CI
test.use({ ...(flag && dynamic) })
test('imported-and-dynamic-alone', async ({ page }) => page.goto('tools'))
