import { test } from '@playwright/test'
import { same } from '../options'

const flag = process.env.CI
test.use({ ...(flag && same) })
test('imported-and-same-alone', async ({ page }) => page.goto('tools'))
