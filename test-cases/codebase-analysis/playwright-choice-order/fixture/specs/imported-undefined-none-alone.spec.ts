import { test } from '@playwright/test'
import { none } from '../options'

const flag = process.env.CI
test.use({ ...(flag ? none : undefined) })
test('imported-undefined-none-alone', async ({ page }) => page.goto('tools'))
