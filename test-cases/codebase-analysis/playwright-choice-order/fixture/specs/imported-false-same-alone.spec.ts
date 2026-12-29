import { test } from '@playwright/test'
import { same } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? same : false) })
test('imported-false-same-alone', async ({ page }) => page.goto('tools'))
